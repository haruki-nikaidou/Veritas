//! The `home_agent.memory` table: what the agent keeps about a member, one
//! record per kind and key, with its embedding when there is one.

use membership::entities::db::member::MemberId;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// What a record is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryKind {
    /// Who the member and the people around them are.
    Profile,
    /// How the member likes things done.
    Preference,
    /// How the homelab and the household are set up.
    Fact,
    /// Anything else.
    Note,
}

impl MemoryKind {
    pub const ALL: [Self; 4] = [Self::Profile, Self::Preference, Self::Fact, Self::Note];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Preference => "preference",
            Self::Fact => "fact",
            Self::Note => "note",
        }
    }

    /// The kind named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == name)
    }
}

impl Type<Postgres> for MemoryKind {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for MemoryKind {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for MemoryKind {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let name = <&str as Decode<Postgres>>::decode(value)?;
        Self::parse(name).ok_or_else(|| format!("unknown memory kind {name:?}").into())
    }
}

/// A row of `home_agent.memory`, without its embedding. `(member_id, kind,
/// key)` is unique; `key` is 1 to 120 characters and `content` 1 to 2000.
/// `embedding_ref` is set exactly when the row has an embedding.
#[derive(Debug, Clone)]
pub struct MemoryEntity {
    pub id: Uuid,
    pub member_id: MemberId,
    pub kind: MemoryKind,
    pub key: String,
    pub content: String,
    /// Shown to the agent in every session.
    pub pinned: bool,
    /// The embedding model that wrote the embedding:
    /// `<provider>/<model>/<dimensions>`.
    pub embedding_ref: Option<String>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for MemoryEntity {}

/// Keep `content` as `member`'s record `kind`/`key` at `at`, replacing one
/// already there and dropping its embedding. The stored row.
#[derive(Debug, Clone)]
pub struct UpsertMemory {
    pub id: Uuid,
    pub member: MemberId,
    pub kind: MemoryKind,
    pub key: String,
    pub content: String,
    pub pinned: bool,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertMemory {
    type Effect = Write<MemoryEntity>;
}

impl Execute<PgSource> for UpsertMemory {
    type Output = MemoryEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertMemory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            MemoryEntity,
            "sql/upsert_memory.sql",
            self.id,
            self.member as MemberId,
            self.kind as MemoryKind,
            self.key,
            self.content,
            self.pinned,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}

/// Store `vector` as record `id`'s embedding, written by `reference`.
#[derive(Debug, Clone)]
pub struct SetMemoryEmbedding {
    pub id: Uuid,
    /// The vector as pgvector's text: `[v1,v2,…]`.
    pub vector: String,
    pub reference: String,
}

impl Query for SetMemoryEmbedding {
    type Effect = Write<MemoryEntity>;
}

impl Execute<PgSource> for SetMemoryEmbedding {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetMemoryEmbedding", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file!(
            "sql/set_memory_embedding.sql",
            self.id,
            self.vector,
            self.reference,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// `member`'s record `kind`/`key`.
#[derive(Debug, Clone)]
pub struct FindMemory {
    pub member: MemberId,
    pub kind: MemoryKind,
    pub key: String,
}

impl Query for FindMemory {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for FindMemory {
    type Output = Option<MemoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMemory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemoryEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "kind" AS "kind: MemoryKind",
                   "key", "content", "pinned", "embedding_ref", "created_at", "updated_at"
               FROM "home_agent"."memory"
               WHERE "member_id" = $1 AND "kind" = $2 AND "key" = $3"#,
            self.member as MemberId,
            self.kind as MemoryKind,
            self.key,
        )
        .fetch_optional(conn)
        .await
    }
}

/// `member`'s records, or those of `kind`, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListMemories {
    pub member: MemberId,
    pub kind: Option<MemoryKind>,
}

impl Query for ListMemories {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for ListMemories {
    type Output = Vec<MemoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListMemories", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        match self.kind {
            Some(kind) => {
                sqlx::query_as!(
                    MemoryEntity,
                    r#"SELECT "id", "member_id" AS "member_id: MemberId",
                           "kind" AS "kind: MemoryKind", "key", "content", "pinned",
                           "embedding_ref", "created_at", "updated_at"
                       FROM "home_agent"."memory"
                       WHERE "member_id" = $1 AND "kind" = $2
                       ORDER BY "updated_at" DESC"#,
                    self.member as MemberId,
                    kind as MemoryKind,
                )
                .fetch_all(conn)
                .await
            }
            None => {
                sqlx::query_as!(
                    MemoryEntity,
                    r#"SELECT "id", "member_id" AS "member_id: MemberId",
                           "kind" AS "kind: MemoryKind", "key", "content", "pinned",
                           "embedding_ref", "created_at", "updated_at"
                       FROM "home_agent"."memory"
                       WHERE "member_id" = $1
                       ORDER BY "updated_at" DESC"#,
                    self.member as MemberId,
                )
                .fetch_all(conn)
                .await
            }
        }
    }
}

/// `member`'s pinned records, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListPinned {
    pub member: MemberId,
}

impl Query for ListPinned {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for ListPinned {
    type Output = Vec<MemoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListPinned", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemoryEntity,
            r#"SELECT "id", "member_id" AS "member_id: MemberId", "kind" AS "kind: MemoryKind",
                   "key", "content", "pinned", "embedding_ref", "created_at", "updated_at"
               FROM "home_agent"."memory"
               WHERE "member_id" = $1 AND "pinned"
               ORDER BY "updated_at" DESC"#,
            self.member as MemberId,
        )
        .fetch_all(conn)
        .await
    }
}

/// How many records `member` has.
#[derive(Debug, Clone, Copy)]
pub struct CountMemories {
    pub member: MemberId,
}

impl Query for CountMemories {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for CountMemories {
    type Output = i64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:CountMemories", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query!(
            r#"SELECT count(*) AS "count!" FROM "home_agent"."memory" WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .fetch_one(conn)
        .await?;
        Ok(row.count)
    }
}

/// Delete `member`'s record `id`; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteMemory {
    pub member: MemberId,
    pub id: Uuid,
}

impl Query for DeleteMemory {
    type Effect = Write<MemoryEntity>;
}

impl Execute<PgSource> for DeleteMemory {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteMemory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "home_agent"."memory" WHERE "id" = $1 AND "member_id" = $2"#,
            self.id,
            self.member as MemberId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Delete `member`'s record `kind`/`key`; whether it existed.
#[derive(Debug, Clone)]
pub struct DeleteMemoryByKey {
    pub member: MemberId,
    pub kind: MemoryKind,
    pub key: String,
}

impl Query for DeleteMemoryByKey {
    type Effect = Write<MemoryEntity>;
}

impl Execute<PgSource> for DeleteMemoryByKey {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteMemoryByKey", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "home_agent"."memory"
               WHERE "member_id" = $1 AND "kind" = $2 AND "key" = $3"#,
            self.member as MemberId,
            self.kind as MemoryKind,
            self.key,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// `member`'s records embedded by `reference`, nearest to `vector` first,
/// at most `limit`, only `kind` when set.
#[derive(Debug, Clone)]
pub struct SearchByVector {
    pub member: MemberId,
    pub reference: String,
    /// The vector as pgvector's text: `[v1,v2,…]`.
    pub vector: String,
    pub kind: Option<MemoryKind>,
    pub limit: i64,
}

impl Query for SearchByVector {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for SearchByVector {
    type Output = Vec<MemoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SearchByVector", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            MemoryEntity,
            "sql/search_memories_by_vector.sql",
            self.member as MemberId,
            self.reference,
            self.vector,
            self.kind.map(MemoryKind::as_str),
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// `member`'s records whose key or content matches the most of `words`
/// (`ILIKE` patterns, already escaped and wrapped in `%`), then the newest,
/// at most `limit`, only `kind` when set. A record matching none is left
/// out.
#[derive(Debug, Clone)]
pub struct SearchByWords {
    pub member: MemberId,
    pub words: Vec<String>,
    pub kind: Option<MemoryKind>,
    pub limit: i64,
}

impl Query for SearchByWords {
    type Effect = Read<MemoryEntity>;
}

impl Execute<PgSource> for SearchByWords {
    type Output = Vec<MemoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SearchByWords", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            MemoryEntity,
            "sql/search_memories_by_words.sql",
            self.member as MemberId,
            &self.words,
            self.kind.map(MemoryKind::as_str),
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
