//! `SkillService`: instructions an agent may load by name.

use crate::entities::db::skill::{
    DeleteSkill as DeleteSkillRow, FindEnabledSkillByName, InsertSkill, ListEnabledSkills,
    ListSkills as ListSkillRows, SkillEntity, UpdateSkill as UpdateSkillRow,
};
use crate::error::{Error, name_taken};
use crate::services::{ManageGuard, now_utc};
use kanau::processor::Processor;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_NAME_CHARS: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 512;
const MAX_BODY_CHARS: usize = 32_000;

/// Manages the skills, and hands them to agents.
#[derive(Clone)]
pub struct SkillService {
    db: Db<PgSource, ReadWrite>,
}

impl SkillService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// Whether `name` is at most 64 characters of lowercase words of
/// `a-z0-9` joined by single `-`s, as the table checks.
pub fn is_skill_name(name: &str) -> bool {
    name.len() <= MAX_NAME_CHARS
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// A skill's checked fields.
struct SkillFields {
    name: String,
    description: String,
    body: String,
}

impl SkillFields {
    /// `InvalidInput` for a malformed name, or a description of 0 or over
    /// 512 characters, or a body of 0 or over 32 000.
    fn parse(name: String, description: String, body: String) -> Result<Self, Error> {
        let description = description.trim().to_owned();
        let within =
            |text: &str, max: usize| !text.trim().is_empty() && text.chars().count() <= max;
        if !is_skill_name(&name)
            || !within(&description, MAX_DESCRIPTION_CHARS)
            || !within(&body, MAX_BODY_CHARS)
        {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(Self {
            name,
            description,
            body,
        })
    }
}

/// Every skill, ordered by name.
pub struct ListSkills {
    pub guard: ManageGuard,
}

impl Processor<ListSkills> for SkillService {
    type Output = Vec<SkillEntity>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, _: ListSkills) -> Result<Vec<SkillEntity>, Error> {
        Ok(self.db.process(ListSkillRows).await?)
    }
}

/// Add a skill. [`Error::NameTaken`] when the name is.
pub struct CreateSkill {
    pub guard: ManageGuard,
    pub name: String,
    pub description: String,
    pub body: String,
    pub enabled: bool,
}

impl Processor<CreateSkill> for SkillService {
    type Output = SkillEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: CreateSkill) -> Result<SkillEntity, Error> {
        let fields = SkillFields::parse(input.name, input.description, input.body)?;
        self.db
            .process(InsertSkill {
                id: Uuid::now_v7(),
                name: fields.name,
                description: fields.description,
                body: fields.body,
                enabled: input.enabled,
            })
            .await
            .map_err(name_taken)
    }
}

/// Change skill `id`. `NotFound` for an unknown one, [`Error::NameTaken`]
/// when another has the name.
pub struct UpdateSkill {
    pub guard: ManageGuard,
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub body: String,
    pub enabled: bool,
}

impl Processor<UpdateSkill> for SkillService {
    type Output = SkillEntity;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: UpdateSkill) -> Result<SkillEntity, Error> {
        let fields = SkillFields::parse(input.name, input.description, input.body)?;
        self.db
            .process(UpdateSkillRow {
                id: input.id,
                name: fields.name,
                description: fields.description,
                body: fields.body,
                enabled: input.enabled,
                at: now_utc(),
            })
            .await
            .map_err(name_taken)?
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// Delete skill `id`. `NotFound` for an unknown one.
pub struct DeleteSkill {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<DeleteSkill> for SkillService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: DeleteSkill) -> Result<(), Error> {
        if !self.db.process(DeleteSkillRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

/// The enabled skills' names and descriptions, ordered by name.
/// Unguarded: for [`AgentService`](crate::services::run::AgentService)
/// only.
pub struct SkillIndex;

impl Processor<SkillIndex> for SkillService {
    type Output = Vec<(String, String)>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, _: SkillIndex) -> Result<Vec<(String, String)>, Error> {
        Ok(self.db.process(ListEnabledSkills).await?)
    }
}

/// The body of the enabled skill `name`; `None` for any other name.
/// Unguarded: for the `load_skill` tool only.
pub struct LoadSkill {
    pub name: String,
}

impl Processor<LoadSkill> for SkillService {
    type Output = Option<String>;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: LoadSkill) -> Result<Option<String>, Error> {
        Ok(self
            .db
            .process(FindEnabledSkillByName { name: input.name })
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_names_are_lowercase_words_joined_by_hyphens() {
        for name in ["torrents", "add-torrent", "a1-b2-c3"] {
            assert!(is_skill_name(name), "{name}");
        }
        for name in ["", "-a", "a-", "a--b", "Add", "a_b", "a b", &"a".repeat(65)] {
            assert!(!is_skill_name(name), "{name:?}");
        }
    }
}
