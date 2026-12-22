//! The `service_storage.member_usage` table: the bytes charged to each
//! member, the sum of its objects' sizes.

use crate::entities::db::object::ObjectEntity;
use crate::entities::db::quota::MemberQuotaEntity;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read};

/// A row of `service_storage.member_usage`. `bytes` is never negative.
#[derive(Debug, Clone)]
pub struct MemberUsageEntity {
    pub member_id: MemberId,
    pub bytes: i64,
}

impl Entity for MemberUsageEntity {}

/// The bytes charged to `member`; `0` when it never stored anything.
#[derive(Debug, Clone, Copy)]
pub struct FindMemberUsage {
    pub member: MemberId,
}

impl Query for FindMemberUsage {
    type Effect = Read<MemberUsageEntity>;
}

impl Execute<PgSource> for FindMemberUsage {
    type Output = i64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMemberUsage", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let bytes = sqlx::query_scalar!(
            r#"SELECT "bytes" FROM "service_storage"."member_usage" WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await?;
        Ok(bytes.unwrap_or(0))
    }
}

/// A member with a limit of its own, or with bytes stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberUsageRow {
    pub member_id: MemberId,
    /// `None`: the default limit applies.
    pub limit_bytes: Option<i64>,
    pub used_bytes: i64,
}

/// The members with a limit of their own or with bytes stored, the biggest
/// first; at most 500.
#[derive(Debug, Clone, Copy)]
pub struct ListMemberUsage;

impl Query for ListMemberUsage {
    type Effect = (Read<MemberUsageEntity>, Read<MemberQuotaEntity>);
}

impl Execute<PgSource> for ListMemberUsage {
    type Output = Vec<MemberUsageRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListMemberUsage", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let rows = sqlx::query_file!("sql/list_member_usage.sql")
            .fetch_all(conn)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| MemberUsageRow {
                member_id: MemberId(row.member_id),
                limit_bytes: row.limit_bytes,
                used_bytes: row.used_bytes,
            })
            .collect())
    }
}

/// A member's objects in one scope, uploads in flight included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeUsageRow {
    pub scope: String,
    pub bytes: i64,
    pub objects: i64,
}

/// `member`'s bytes and objects by scope, the biggest first.
#[derive(Debug, Clone, Copy)]
pub struct SumUsageByScope {
    pub member: MemberId,
}

impl Query for SumUsageByScope {
    type Effect = Read<ObjectEntity>;
}

impl Execute<PgSource> for SumUsageByScope {
    type Output = Vec<ScopeUsageRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SumUsageByScope", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            ScopeUsageRow,
            "sql/sum_usage_by_scope.sql",
            self.member as MemberId,
        )
        .fetch_all(conn)
        .await
    }
}
