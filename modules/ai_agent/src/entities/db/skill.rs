//! The `ai_agent.skill` table: instructions an agent may load by name.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `ai_agent.skill`. `name` is unique, at most 64 characters of
/// lowercase words of `a-z0-9` joined by `-`.
#[derive(Debug, Clone)]
pub struct SkillEntity {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub body: String,
    pub enabled: bool,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for SkillEntity {}

/// Every skill, ordered by name.
#[derive(Debug, Clone, Copy)]
pub struct ListSkills;

impl Query for ListSkills {
    type Effect = Read<SkillEntity>;
}

impl Execute<PgSource> for ListSkills {
    type Output = Vec<SkillEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SkillEntity,
            r#"SELECT "id", "name", "description", "body", "enabled", "created_at", "updated_at"
               FROM "ai_agent"."skill"
               ORDER BY "name""#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The enabled skills' names and descriptions, ordered by name.
#[derive(Debug, Clone, Copy)]
pub struct ListEnabledSkills;

impl Query for ListEnabledSkills {
    type Effect = Read<SkillEntity>;
}

impl Execute<PgSource> for ListEnabledSkills {
    type Output = Vec<(String, String)>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let rows = sqlx::query!(
            r#"SELECT "name", "description" FROM "ai_agent"."skill"
               WHERE "enabled" ORDER BY "name""#,
        )
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.name, row.description))
            .collect())
    }
}

/// The body of the enabled skill `name`.
#[derive(Debug, Clone)]
pub struct FindEnabledSkillByName {
    pub name: String,
}

impl Query for FindEnabledSkillByName {
    type Effect = Read<SkillEntity>;
}

impl Execute<PgSource> for FindEnabledSkillByName {
    type Output = Option<String>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_scalar!(
            r#"SELECT "body" FROM "ai_agent"."skill" WHERE "name" = $1 AND "enabled""#,
            self.name,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Add a skill. A taken name is a unique violation.
#[derive(Debug, Clone)]
pub struct InsertSkill {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub body: String,
    pub enabled: bool,
}

impl Query for InsertSkill {
    type Effect = Write<SkillEntity>;
}

impl Execute<PgSource> for InsertSkill {
    type Output = SkillEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SkillEntity,
            r#"INSERT INTO "ai_agent"."skill" ("id", "name", "description", "body", "enabled")
               VALUES ($1, $2, $3, $4, $5)
               RETURNING "id", "name", "description", "body", "enabled", "created_at", "updated_at""#,
            self.id,
            self.name,
            self.description,
            self.body,
            self.enabled,
        )
        .fetch_one(conn)
        .await
    }
}

/// Change skill `id` at `at`. The changed row, or `None` if there is none.
/// A taken name is a unique violation.
#[derive(Debug, Clone)]
pub struct UpdateSkill {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub body: String,
    pub enabled: bool,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpdateSkill {
    type Effect = Write<SkillEntity>;
}

impl Execute<PgSource> for UpdateSkill {
    type Output = Option<SkillEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SkillEntity,
            r#"UPDATE "ai_agent"."skill"
               SET "name" = $2, "description" = $3, "body" = $4, "enabled" = $5, "updated_at" = $6
               WHERE "id" = $1
               RETURNING "id", "name", "description", "body", "enabled", "created_at", "updated_at""#,
            self.id,
            self.name,
            self.description,
            self.body,
            self.enabled,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete skill `id`; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSkill {
    pub id: Uuid,
}

impl Query for DeleteSkill {
    type Effect = Write<SkillEntity>;
}

impl Execute<PgSource> for DeleteSkill {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(r#"DELETE FROM "ai_agent"."skill" WHERE "id" = $1"#, self.id)
            .execute(conn)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
