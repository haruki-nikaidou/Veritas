//! The `home_agent.approval` table: destructive operations the agent asked
//! the member to allow.

use crate::entities::db::session::SessionId;
use serde_json::Value;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Where an approval stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalState {
    /// The member has not answered.
    Pending,
    /// Allowed, and not yet used.
    Approved,
    Denied,
    /// Allowed, and the operation was called with it.
    Used,
}

impl ApprovalState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Denied => "denied",
            Self::Used => "used",
        }
    }
}

impl Type<Postgres> for ApprovalState {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for ApprovalState {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for ApprovalState {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        match <&str as Decode<Postgres>>::decode(value)? {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "denied" => Ok(Self::Denied),
            "used" => Ok(Self::Used),
            other => Err(format!("unknown approval state {other:?}").into()),
        }
    }
}

/// A row of `home_agent.approval`. `decided_at` is `None` exactly while
/// pending.
#[derive(Debug, Clone)]
pub struct ApprovalEntity {
    pub id: Uuid,
    pub session_id: SessionId,
    pub toolset: String,
    pub op: String,
    /// The operation's argument; the approval holds for exactly this value.
    pub args: Value,
    pub state: ApprovalState,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub decided_at: Option<PrimitiveDateTime>,
}

impl Entity for ApprovalEntity {}

/// Ask the member to allow `toolset.op` with `args` in session `session`,
/// unless that is pending already. The pending row's ID.
#[derive(Debug, Clone)]
pub struct RequestApproval {
    pub id: Uuid,
    pub session: SessionId,
    pub toolset: String,
    pub op: String,
    pub args: Value,
}

impl Query for RequestApproval {
    type Effect = Write<ApprovalEntity>;
}

impl Execute<PgSource> for RequestApproval {
    type Output = Uuid;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RequestApproval", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query_file!(
            "sql/request_approval.sql",
            self.id,
            self.session as SessionId,
            self.toolset,
            self.op,
            self.args,
        )
        .fetch_one(conn)
        .await?;
        Ok(row.id)
    }
}

/// Use an approval of `toolset.op` with exactly `args` in session
/// `session`, the earliest decided first; whether there was one.
#[derive(Debug, Clone)]
pub struct ConsumeApproval {
    pub session: SessionId,
    pub toolset: String,
    pub op: String,
    pub args: Value,
}

impl Query for ConsumeApproval {
    type Effect = Write<ApprovalEntity>;
}

impl Execute<PgSource> for ConsumeApproval {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ConsumeApproval", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let used = sqlx::query_file!(
            "sql/consume_approval.sql",
            self.session as SessionId,
            self.toolset,
            self.op,
            self.args,
        )
        .execute(conn)
        .await?;
        Ok(used.rows_affected() > 0)
    }
}

/// Answer the pending approval `id` of session `session` with `state` at
/// `at`. The answered row, or `None` when there is no such pending one.
#[derive(Debug, Clone, Copy)]
pub struct DecideApproval {
    pub id: Uuid,
    pub session: SessionId,
    pub state: ApprovalState,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for DecideApproval {
    type Effect = Write<ApprovalEntity>;
}

impl Execute<PgSource> for DecideApproval {
    type Output = Option<ApprovalEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DecideApproval", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ApprovalEntity,
            r#"UPDATE "home_agent"."approval" SET "state" = $3, "decided_at" = $4
               WHERE "id" = $1 AND "session_id" = $2 AND "state" = 'pending'
               RETURNING "id", "session_id" AS "session_id: SessionId", "toolset", "op", "args",
                   "state" AS "state: ApprovalState", "created_at", "decided_at""#,
            self.id,
            self.session as SessionId,
            self.state as ApprovalState,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Session `session`'s pending approvals, oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListPendingApprovals {
    pub session: SessionId,
}

impl Query for ListPendingApprovals {
    type Effect = Read<ApprovalEntity>;
}

impl Execute<PgSource> for ListPendingApprovals {
    type Output = Vec<ApprovalEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListPendingApprovals", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ApprovalEntity,
            r#"SELECT "id", "session_id" AS "session_id: SessionId", "toolset", "op", "args",
                   "state" AS "state: ApprovalState", "created_at", "decided_at"
               FROM "home_agent"."approval"
               WHERE "session_id" = $1 AND "state" = 'pending'
               ORDER BY "created_at""#,
            self.session as SessionId,
        )
        .fetch_all(conn)
        .await
    }
}
