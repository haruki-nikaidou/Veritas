//! The `home_agent.session` table: a conversation between a member and
//! their agent.

use membership::entities::db::member::MemberId;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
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

/// How much a model thinks before answering: a level of rig's reasoning
/// choices, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReasoningLevel {
    Off,
    Minimal,
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl ReasoningLevel {
    /// Rig's name of the level, as the tables store it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// The level rig names `name`.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "off" => Self::Off,
            "minimal" => Self::Minimal,
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            "xhigh" => Self::XHigh,
            "max" => Self::Max,
            _ => return None,
        })
    }
}

impl Type<Postgres> for ReasoningLevel {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for ReasoningLevel {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for ReasoningLevel {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let name = <&str as Decode<Postgres>>::decode(value)?;
        Self::named(name).ok_or_else(|| format!("unknown reasoning level {name:?}").into())
    }
}

/// A row of `home_agent.session`. `title` is at most 120 characters;
/// `summary_through_seq`, `context_tokens` and `total_tokens` are never
/// negative.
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
    /// Tokens the last model call read and wrote: how full the model's
    /// context is.
    pub context_tokens: i64,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
    /// `None`: the model's own.
    pub reasoning: Option<ReasoningLevel>,
    /// Tokens all its model calls read and wrote, summaries and titles
    /// included.
    pub total_tokens: i64,
}

impl Entity for SessionEntity {}

/// Add a session of `member`.
#[derive(Debug, Clone)]
pub struct InsertSession {
    pub id: SessionId,
    pub member: MemberId,
    pub model: Option<Uuid>,
    pub reasoning: Option<ReasoningLevel>,
    pub toolsets: Vec<String>,
    pub internet: bool,
}

impl Query for InsertSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for InsertSession {
    type Output = SessionEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertSession", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"INSERT INTO "home_agent"."session" ("id", "member_id", "model_id", "reasoning", "toolsets", "internet")
               VALUES ($1, $2, $3, $4, $5, $6)
               RETURNING "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens""#,
            self.id as SessionId,
            self.member as MemberId,
            self.model,
            self.reasoning as Option<ReasoningLevel>,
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

    #[tracing::instrument(name = "SQL:FindSession", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"SELECT "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens"
               FROM "home_agent"."session"
               WHERE "id" = $1 AND "member_id" = $2"#,
            self.id as SessionId,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Session `id`, whoever's it is: for hooks, which have no caller.
#[derive(Debug, Clone, Copy)]
pub struct FindSessionById {
    pub id: SessionId,
}

impl Query for FindSessionById {
    type Effect = Read<SessionEntity>;
}

impl Execute<PgSource> for FindSessionById {
    type Output = Option<SessionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSessionById", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"SELECT "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens"
               FROM "home_agent"."session"
               WHERE "id" = $1"#,
            self.id as SessionId,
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

    #[tracing::instrument(name = "SQL:ListSessions", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"SELECT "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens"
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

    #[tracing::instrument(name = "SQL:DeleteSession", skip_all, err)]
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

/// Replace the title, model, thinking level, toolsets and internet access
/// of `member`'s session `id` at `at`. The changed row, or `None` if there
/// is none.
#[derive(Debug, Clone)]
pub struct UpdateSession {
    pub id: SessionId,
    pub member: MemberId,
    pub title: String,
    pub model: Option<Uuid>,
    pub reasoning: Option<ReasoningLevel>,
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

    #[tracing::instrument(name = "SQL:UpdateSession", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"UPDATE "home_agent"."session"
               SET "title" = $3, "model_id" = $4, "reasoning" = $5, "toolsets" = $6,
                   "internet" = $7, "updated_at" = $8
               WHERE "id" = $1 AND "member_id" = $2
               RETURNING "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens""#,
            self.id as SessionId,
            self.member as MemberId,
            self.title,
            self.model,
            self.reasoning as Option<ReasoningLevel>,
            &self.toolsets,
            self.internet,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Title `member`'s session `id` `title` at `at`. The changed row, or
/// `None` if there is none.
#[derive(Debug, Clone)]
pub struct SetTitle {
    pub id: SessionId,
    pub member: MemberId,
    pub title: String,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for SetTitle {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for SetTitle {
    type Output = Option<SessionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SessionEntity,
            r#"UPDATE "home_agent"."session" SET "title" = $3, "updated_at" = $4
               WHERE "id" = $1 AND "member_id" = $2
               RETURNING "id" AS "id: SessionId", "member_id" AS "member_id: MemberId", "title",
                   "model_id", "toolsets", "internet", "summary", "summary_through_seq",
                   "context_tokens", "created_at", "updated_at",
                   "reasoning" AS "reasoning: ReasoningLevel", "total_tokens""#,
            self.id as SessionId,
            self.member as MemberId,
            self.title,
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

    #[tracing::instrument(name = "SQL:SetSummary", skip_all, err)]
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

    #[tracing::instrument(name = "SQL:TouchSession", skip_all, err)]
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

    #[tracing::instrument(name = "SQL:NameSession", skip_all, err)]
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

/// Title session `id` `title` while its title is still `from`; whether it
/// did.
#[derive(Debug, Clone)]
pub struct RetitleSession {
    pub id: SessionId,
    pub from: String,
    pub title: String,
}

impl Query for RetitleSession {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for RetitleSession {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RetitleSession", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "home_agent"."session" SET "title" = $3 WHERE "id" = $1 AND "title" = $2"#,
            self.id as SessionId,
            self.from,
            self.title,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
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

    #[tracing::instrument(name = "SQL:FinishTurn", skip_all, err)]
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

/// Count `tokens` more that session `id`'s model calls read and wrote.
#[derive(Debug, Clone, Copy)]
pub struct AddTokens {
    pub id: SessionId,
    pub tokens: i64,
}

impl Query for AddTokens {
    type Effect = Write<SessionEntity>;
}

impl Execute<PgSource> for AddTokens {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:AddTokens", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"UPDATE "home_agent"."session" SET "total_tokens" = "total_tokens" + $2
               WHERE "id" = $1"#,
            self.id as SessionId,
            self.tokens,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}
