//! The `home_agent.turn` table: a session's turns, and how each ended.

use crate::entities::db::session::SessionId;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Where a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnState {
    Running,
    /// The agent answered.
    Finished,
    Failed,
    /// The member stopped it.
    Cancelled,
    /// The process running it stopped; found running after its lock expired.
    Interrupted,
}

impl TurnState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Finished => "finished",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }
}

impl Type<Postgres> for TurnState {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for TurnState {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for TurnState {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        match <&str as Decode<Postgres>>::decode(value)? {
            "running" => Ok(Self::Running),
            "finished" => Ok(Self::Finished),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "interrupted" => Ok(Self::Interrupted),
            other => Err(format!("unknown turn state {other:?}").into()),
        }
    }
}

/// A row of `home_agent.turn`. `ended_at` is `None` exactly while running.
#[derive(Debug, Clone)]
pub struct TurnEntity {
    pub id: Uuid,
    pub session_id: SessionId,
    pub state: TurnState,
    /// UTC.
    pub started_at: PrimitiveDateTime,
    /// UTC.
    pub ended_at: Option<PrimitiveDateTime>,
    /// The sign-in session of the caller that started it; `None` for turns
    /// older than the column.
    pub sign_in: Option<Uuid>,
}

impl Entity for TurnEntity {}

/// Turn `id` of session `session` starts running at `at`, for the caller
/// signed in as `sign_in`.
#[derive(Debug, Clone, Copy)]
pub struct StartTurn {
    pub id: Uuid,
    pub session: SessionId,
    pub sign_in: Uuid,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for StartTurn {
    type Effect = Write<TurnEntity>;
}

impl Execute<PgSource> for StartTurn {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:StartTurn", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"INSERT INTO "home_agent"."turn" ("id", "session_id", "sign_in", "started_at")
               VALUES ($1, $2, $3, $4)"#,
            self.id,
            self.session as SessionId,
            self.sign_in,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// The sign-in session turn `id` of session `session` started as: `None`
/// for no such turn, `Some(None)` for a turn older than the column.
#[derive(Debug, Clone, Copy)]
pub struct FindTurnSignIn {
    pub id: Uuid,
    pub session: SessionId,
}

impl Query for FindTurnSignIn {
    type Effect = Read<TurnEntity>;
}

impl Execute<PgSource> for FindTurnSignIn {
    type Output = Option<Option<Uuid>>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTurnSignIn", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query!(
            r#"SELECT "sign_in" FROM "home_agent"."turn" WHERE "id" = $1 AND "session_id" = $2"#,
            self.id,
            self.session as SessionId,
        )
        .fetch_optional(conn)
        .await?;
        Ok(row.map(|row| row.sign_in))
    }
}

/// Running turn `id` ends as `state` (not `Running`) at `at`; whether it
/// was still running.
#[derive(Debug, Clone, Copy)]
pub struct EndTurn {
    pub id: Uuid,
    pub state: TurnState,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for EndTurn {
    type Effect = Write<TurnEntity>;
}

impl Execute<PgSource> for EndTurn {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:EndTurn", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "home_agent"."turn" SET "state" = $2, "ended_at" = $3
               WHERE "id" = $1 AND "state" = 'running'"#,
            self.id,
            self.state as TurnState,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// The IDs of session `session`'s running turns, oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListRunningTurns {
    pub session: SessionId,
}

impl Query for ListRunningTurns {
    type Effect = Read<TurnEntity>;
}

impl Execute<PgSource> for ListRunningTurns {
    type Output = Vec<Uuid>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListRunningTurns", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_scalar!(
            r#"SELECT "id" FROM "home_agent"."turn"
               WHERE "session_id" = $1 AND "state" = 'running'
               ORDER BY "started_at""#,
            self.session as SessionId,
        )
        .fetch_all(conn)
        .await
    }
}
