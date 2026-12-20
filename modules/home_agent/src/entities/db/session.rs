//! The `home_agent.session` table: a conversation between a member and
//! their agent.

use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct SessionId(pub Uuid);

impl SessionId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// A row of `home_agent.session`. `title` is at most 120 characters;
/// `summary_through_seq` and `context_tokens` are never negative.
#[derive(Debug, Clone)]
pub struct SessionEntity {
    pub id: SessionId,
    pub member_id: MemberId,
    /// Empty until the first message names it.
    pub title: String,
    /// `None`: the default model.
    pub model_id: Option<Uuid>,
    /// Namespaces of the toolsets its scripts may use.
    pub toolsets: Vec<String>,
    /// Whether its scripts may fetch public URLs.
    pub internet: bool,
    /// What the messages up to `summary_through_seq` said; `None` before
    /// the first summary.
    pub summary: Option<String>,
    pub summary_through_seq: i64,
    /// Tokens the last model call read and wrote.
    pub context_tokens: i64,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for SessionEntity {}

/// Add a session of `member`.
#[derive(Debug, Clone)]
pub struct InsertSession {
    pub id: SessionId,
    pub member: MemberId,
    pub model: Option<Uuid>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Query for InsertSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for InsertSession {
    type Output = SessionEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"INSERT INTO "home_agent"."session" ("id", "member_id", "model_id", "toolsets", "internet")
               VALUES ($1, $2, $3, $4, $5)
               RETURNING "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at""#,
            self.id as SessionId,
            self.member as MemberId,
            self.model,
            &self.toolsets,
            self.internet,
        )
        .fetch_one(conn)
        .await
    }
}

/// `member`'s session `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindSession {
    pub id: SessionId,
    pub member: MemberId,
}

impl Query for FindSession {
    type Effect = Read<SessionEntity>;
}

impl Execute<PgSource> for FindSession {
    type Output = Option<SessionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"SELECT "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at"
               FROM "home_agent"."session"
               WHERE "id" = $1 AND "member_id" = $2"#,
            self.id as SessionId,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// `member`'s `limit` most recently updated sessions, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListSessions {
    pub member: MemberId,
    pub limit: i64,
}

impl Query for ListSessions {
    type Effect = Read<SessionEntity>;
}

impl Execute<PgSource> for ListSessions {
    type Output = Vec<SessionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"SELECT "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at"
               FROM "home_agent"."session"
               WHERE "member_id" = $1
               ORDER BY "updated_at" DESC
               LIMIT $2"#,
            self.member as MemberId,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// Delete `member`'s session `id` with its messages and approvals; whether
/// it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSession {
    pub id: SessionId,
    pub member: MemberId,
}

impl Query for DeleteSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for DeleteSession {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "home_agent"."session" WHERE "id" = $1 AND "member_id" = $2"#,
            self.id as SessionId,
            self.member as MemberId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Replace the title, model, toolsets and internet access of `member`'s
/// session `id` at `at`. The changed row, or `None` if there is none.
#[derive(Debug, Clone)]
pub struct UpdateSession {
    pub id: SessionId,
    pub member: MemberId,
    pub title: String,
    pub model: Option<Uuid>,
    pub toolsets: Vec<String>,
    pub internet: bool,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpdateSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for UpdateSession {
    type Output = Option<SessionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"UPDATE "home_agent"."session"
               SET "title" = $3, "model_id" = $4, "toolsets" = $5, "internet" = $6, "updated_at" = $7
               WHERE "id" = $1 AND "member_id" = $2
               RETURNING "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at""#,
            self.id as SessionId,
            self.member as MemberId,
            self.title,
            self.model,
            &self.toolsets,
            self.internet,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Keep `summary` as what session `id`'s messages up to `through_seq` said.
#[derive(Debug, Clone)]
pub struct SetSummary {
    pub id: SessionId,
    pub summary: String,
    pub through_seq: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for SetSummary {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for SetSummary {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "home_agent"."session"
               SET "summary" = $2, "summary_through_seq" = $3, "updated_at" = $4
               WHERE "id" = $1"#,
            self.id as SessionId,
            self.summary,
            self.through_seq,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Mark session `id` updated at `at`.
#[derive(Debug, Clone, Copy)]
pub struct TouchSession {
    pub id: SessionId,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for TouchSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for TouchSession {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "home_agent"."session" SET "updated_at" = $2 WHERE "id" = $1"#,
            self.id as SessionId,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Title session `id` `title`, unless it has a title already.
#[derive(Debug, Clone)]
pub struct NameSession {
    pub id: SessionId,
    pub title: String,
}

impl Query for NameSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for NameSession {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "home_agent"."session" SET "title" = $2 WHERE "id" = $1 AND "title" = ''"#,
            self.id as SessionId,
            self.title,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Record that session `id`'s last model call read and wrote
/// `context_tokens`, at `at`.
#[derive(Debug, Clone, Copy)]
pub struct FinishTurn {
    pub id: SessionId,
    pub context_tokens: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for FinishTurn {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for FinishTurn {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "home_agent"."session" SET "context_tokens" = $2, "updated_at" = $3
               WHERE "id" = $1"#,
            self.id as SessionId,
            self.context_tokens,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}
