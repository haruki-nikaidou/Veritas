//! The `service_storage.member_quota` table: the members with a storage
//! limit of their own. Any other member has the default limit
//! (`@service_storage/quota`).

use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `service_storage.member_quota`. `limit_bytes` is never
/// negative.
#[derive(Debug, Clone)]
pub struct MemberQuotaEntity {
    pub member_id: MemberId,
    pub limit_bytes: i64,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for MemberQuotaEntity {}

/// The limit of `member`, if it has one of its own.
#[derive(Debug, Clone, Copy)]
pub struct FindMemberQuota {
    pub member: MemberId,
}

impl Query for FindMemberQuota {
    type Effect = Read<MemberQuotaEntity>;
}

impl Execute<PgSource> for FindMemberQuota {
    type Output = Option<MemberQuotaEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindMemberQuota", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemberQuotaEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "limit_bytes", "updated_at"
               FROM "service_storage"."member_quota"
               WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Give `member` a limit of its own at `at`, replacing any. An unknown
/// member is a foreign key violation.
#[derive(Debug, Clone, Copy)]
pub struct UpsertMemberQuota {
    pub member: MemberId,
    pub limit_bytes: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertMemberQuota {
    type Effect = Write<MemberQuotaEntity>;
}

impl Execute<PgSource> for UpsertMemberQuota {
    type Output = MemberQuotaEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertMemberQuota", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MemberQuotaEntity,
            r#"INSERT INTO "service_storage"."member_quota" ("member_id", "limit_bytes", "updated_at")
               VALUES ($1, $2, $3)
               ON CONFLICT ("member_id") DO UPDATE
               SET "limit_bytes" = EXCLUDED."limit_bytes",
                   "updated_at" = EXCLUDED."updated_at"
               RETURNING "member_id" AS "member_id: MemberId", "limit_bytes", "updated_at""#,
            self.member as MemberId,
            self.limit_bytes,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}

/// Drop `member`'s own limit; whether it had one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteMemberQuota {
    pub member: MemberId,
}

impl Query for DeleteMemberQuota {
    type Effect = Write<MemberQuotaEntity>;
}

impl Execute<PgSource> for DeleteMemberQuota {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteMemberQuota", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "service_storage"."member_quota" WHERE "member_id" = $1"#,
            self.member as MemberId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
