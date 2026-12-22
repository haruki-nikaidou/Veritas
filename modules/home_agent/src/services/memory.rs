//! `MemoryBank`: short records the agent keeps about a member, one per kind
//! and key, found by meaning when an embedding model is set and by keyword
//! always.

use crate::entities::db::memory::{
    CountMemories, DeleteMemory as DeleteMemoryRow, DeleteMemoryByKey, FindMemory,
    ListMemories as ListMemoryRows, ListPinned, MemoryEntity, MemoryKind, SearchByVector,
    SearchByWords, SetMemoryEmbedding, UpsertMemory,
};
use crate::error::Error;
use crate::services::{UseGuard, member_of, now_utc};
use crate::utils::like::word_patterns;
use ai_agent::services::embedding::{Embed, EmbeddingService};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The most records a member keeps.
const MAX_RECORDS: i64 = 2_000;
const MAX_KEY_CHARS: usize = 120;
const MAX_CONTENT_CHARS: usize = 2_000;
/// The most records a search answers.
const MAX_RESULTS: u32 = 20;

/// `vector` as pgvector's text: `[v1,v2,…]`.
fn vector_text(vector: &[f32]) -> String {
    let values: Vec<String> = vector.iter().map(f32::to_string).collect();
    format!("[{}]", values.join(","))
}

/// Keeps and finds records.
#[derive(Clone)]
pub struct MemoryBank {
    db: Db<PgSource, ReadWrite>,
    embedder: EmbeddingService,
}

impl MemoryBank {
    pub const fn new(db: Db<PgSource, ReadWrite>, embedder: EmbeddingService) -> Self {
        Self { db, embedder }
    }

    /// Keep `content` as `member`'s record `kind`/`key`, replacing one
    /// already there, and embed it when an embedding model is set (a
    /// failure leaves it without). `InvalidInput` for a key not 1 to 120
    /// characters, content not 1 to 2000, or a new key past 2000 records.
    #[tracing::instrument(name = "Service:MemoryBank.save", skip_all, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn save(
        &self,
        member: MemberId,
        kind: MemoryKind,
        key: &str,
        content: &str,
        pinned: bool,
    ) -> Result<MemoryEntity, Error> {
        let key = key.trim();
        let content = content.trim();
        if !(1..=MAX_KEY_CHARS).contains(&key.chars().count())
            || !(1..=MAX_CONTENT_CHARS).contains(&content.chars().count())
        {
            return Err(base::Error::InvalidInput.into());
        }
        let existing = self
            .db
            .process(FindMemory {
                member,
                kind,
                key: key.to_owned(),
            })
            .await?;
        if existing.is_none() && self.db.process(CountMemories { member }).await? >= MAX_RECORDS {
            return Err(base::Error::InvalidInput.into());
        }
        let row = self
            .db
            .process(UpsertMemory {
                id: Uuid::now_v7(),
                member,
                kind,
                key: key.to_owned(),
                content: content.to_owned(),
                pinned,
                at: now_utc(),
            })
            .await?;
        self.embed(&row).await;
        Ok(row)
    }

    /// Embed `row`, when an embedding model is set; a failure is logged.
    async fn embed(&self, row: &MemoryEntity) {
        let embedded = self
            .embedder
            .process(Embed {
                member: row.member_id,
                texts: vec![format!("{}\n{}", row.key, row.content)],
            })
            .await;
        let (reference, vector) = match embedded {
            Ok(Some(embedded)) => match embedded.vectors.into_iter().next() {
                Some(vector) => (embedded.reference, vector),
                None => return,
            },
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "a memory record was kept without an embedding");
                return;
            }
        };
        let stored = self
            .db
            .process(SetMemoryEmbedding {
                id: row.id,
                vector: vector_text(&vector),
                reference,
            })
            .await;
        if let Err(error) = stored {
            tracing::warn!(%error, "a memory record's embedding was not stored");
        }
    }

    /// `member`'s records that bear on `query`, only `kind` when set, at
    /// most `limit` (1 to 20): the nearest by meaning first when an
    /// embedding model is set, then those sharing the most words.
    #[tracing::instrument(name = "Service:MemoryBank.search", skip_all, err, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn search(
        &self,
        member: MemberId,
        query: &str,
        kind: Option<MemoryKind>,
        limit: u32,
    ) -> Result<Vec<MemoryEntity>, Error> {
        let limit = i64::from(limit.clamp(1, MAX_RESULTS));
        let mut found = match self
            .embedder
            .process(Embed {
                member,
                texts: vec![query.to_owned()],
            })
            .await
        {
            Ok(Some(embedded)) => match embedded.vectors.first() {
                Some(vector) => {
                    self.db
                        .process(SearchByVector {
                            member,
                            reference: embedded.reference.clone(),
                            vector: vector_text(vector),
                            kind,
                            limit,
                        })
                        .await?
                }
                None => Vec::new(),
            },
            Ok(None) => Vec::new(),
            Err(error) => {
                tracing::warn!(%error, "a memory search fell back to keywords");
                Vec::new()
            }
        };
        let words = word_patterns(query);
        if !words.is_empty() {
            let by_words = self
                .db
                .process(SearchByWords {
                    member,
                    words,
                    kind,
                    limit,
                })
                .await?;
            for row in by_words {
                if !found.iter().any(|kept| kept.id == row.id) {
                    found.push(row);
                }
            }
        }
        found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(found)
    }

    /// `member`'s pinned records, newest first.
    pub async fn pinned(&self, member: MemberId) -> Result<Vec<MemoryEntity>, Error> {
        Ok(self.db.process(ListPinned { member }).await?)
    }

    /// `member`'s record `kind`/`key`.
    pub async fn get(
        &self,
        member: MemberId,
        kind: MemoryKind,
        key: &str,
    ) -> Result<Option<MemoryEntity>, Error> {
        Ok(self
            .db
            .process(FindMemory {
                member,
                kind,
                key: key.trim().to_owned(),
            })
            .await?)
    }

    /// `member`'s records, or those of `kind`, newest first.
    pub async fn list(
        &self,
        member: MemberId,
        kind: Option<MemoryKind>,
    ) -> Result<Vec<MemoryEntity>, Error> {
        Ok(self.db.process(ListMemoryRows { member, kind }).await?)
    }

    /// Delete `member`'s record `kind`/`key`; whether it existed.
    pub async fn remove(
        &self,
        member: MemberId,
        kind: MemoryKind,
        key: &str,
    ) -> Result<bool, Error> {
        Ok(self
            .db
            .process(DeleteMemoryByKey {
                member,
                kind,
                key: key.trim().to_owned(),
            })
            .await?)
    }
}

/// The guard's member's records, or those of `kind`, newest first.
pub struct ListMemories {
    pub guard: UseGuard,
    pub kind: Option<MemoryKind>,
}

impl Processor<ListMemories> for MemoryBank {
    type Output = Vec<MemoryEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListMemories", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListMemories) -> Result<Vec<MemoryEntity>, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        self.list(member, input.kind).await
    }
}

/// Keep a record of the guard's member, as [`MemoryBank::save`] does.
pub struct SaveMemory {
    pub guard: UseGuard,
    pub kind: MemoryKind,
    pub key: String,
    pub content: String,
    pub pinned: bool,
}

impl Processor<SaveMemory> for MemoryBank {
    type Output = MemoryEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:SaveMemory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SaveMemory) -> Result<MemoryEntity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        self.save(member, input.kind, &input.key, &input.content, input.pinned)
            .await
    }
}

/// Delete the guard's member's record `id`; whether it existed.
pub struct DeleteMemory {
    pub guard: UseGuard,
    pub id: Uuid,
}

impl Processor<DeleteMemory> for MemoryBank {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteMemory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteMemory) -> Result<bool, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        Ok(self
            .db
            .process(DeleteMemoryRow {
                member,
                id: input.id,
            })
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vector_is_written_as_pgvector_text() {
        assert_eq!(vector_text(&[1.0, -0.5, 0.25]), "[1,-0.5,0.25]");
    }
}
