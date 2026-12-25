//! The `service_storage.object` table: the objects services keep for
//! members, each at `<member_id>/<scope>/<key>` in the bucket.

use crate::entities::db::usage::MemberUsageEntity;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `service_storage.object`. `scope` is a scope name, `key` an
/// object key, and `size_bytes` is never negative. Never rewritten but for
/// `stored_at`.
#[derive(Debug, Clone)]
pub struct ObjectEntity {
    pub member_id: MemberId,
    pub scope: String,
    pub key: String,
    pub size_bytes: i64,
    /// When the upload began, UTC.
    pub created_at: PrimitiveDateTime,
    /// When the upload finished, UTC. `None`: in flight or died; charged,
    /// not readable.
    pub stored_at: Option<PrimitiveDateTime>,
}

impl Entity for ObjectEntity {}

/// Charge `size_bytes` to `member` unless that takes it over `limit_bytes`,
/// and record the object as an upload in flight since `at`. Outputs `false`
/// over the limit. A taken key is a unique violation and an unknown member
/// a foreign key violation; neither charges anything.
#[derive(Debug, Clone)]
pub struct ReserveObject {
    pub member: MemberId,
    pub scope: String,
    pub key: String,
    pub size_bytes: i64,
    pub limit_bytes: i64,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for ReserveObject {
    type Effect = (Write<ObjectEntity>, Write<MemberUsageEntity>);
}

impl Execute<PgSource> for ReserveObject {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReserveObject", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query_file!(
            "sql/reserve_object.sql",
            self.member as MemberId,
            self.scope,
            self.key,
            self.size_bytes,
            self.limit_bytes,
            self.at,
        )
        .fetch_optional(conn)
        .await?;
        Ok(row.is_some())
    }
}

/// Mark the object's upload finished at `at`; `false` when the reservation
/// is gone.
#[derive(Debug, Clone)]
pub struct ConfirmObject {
    pub member: MemberId,
    pub scope: String,
    pub key: String,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for ConfirmObject {
    type Effect = Write<ObjectEntity>;
}

impl Execute<PgSource> for ConfirmObject {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ConfirmObject", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "service_storage"."object" SET "stored_at" = $4
               WHERE "member_id" = $1 AND "scope" = $2 AND "key" = $3"#,
            self.member as MemberId,
            self.scope,
            self.key,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Forget the object and give its bytes back; whether it existed.
#[derive(Debug, Clone)]
pub struct ReleaseObject {
    pub member: MemberId,
    pub scope: String,
    pub key: String,
}

impl Query for ReleaseObject {
    type Effect = (Write<ObjectEntity>, Write<MemberUsageEntity>);
}

impl Execute<PgSource> for ReleaseObject {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ReleaseObject", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query_file!(
            "sql/release_object.sql",
            self.member as MemberId,
            self.scope,
            self.key,
        )
        .fetch_optional(conn)
        .await?;
        Ok(row.is_some())
    }
}

/// The object, in any state.
#[derive(Debug, Clone)]
pub struct FindObject {
    pub member: MemberId,
    pub scope: String,
    pub key: String,
}

impl Query for FindObject {
    type Effect = Read<ObjectEntity>;
}

impl Execute<PgSource> for FindObject {
    type Output = Option<ObjectEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindObject", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ObjectEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "scope", "key", "size_bytes",
                   "created_at", "stored_at"
               FROM "service_storage"."object"
               WHERE "member_id" = $1 AND "scope" = $2 AND "key" = $3"#,
            self.member as MemberId,
            self.scope,
            self.key,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The stored objects of `member` in `scope` whose key starts with
/// `prefix` and sorts after `after`, by key; at most `limit`.
#[derive(Debug, Clone)]
pub struct ListObjects {
    pub member: MemberId,
    pub scope: String,
    pub prefix: String,
    pub after: Option<String>,
    pub limit: i64,
}

impl Query for ListObjects {
    type Effect = Read<ObjectEntity>;
}

impl Execute<PgSource> for ListObjects {
    type Output = Vec<ObjectEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListObjects", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let rows = sqlx::query_file!(
            "sql/list_objects.sql",
            self.member as MemberId,
            self.scope,
            self.prefix,
            self.after,
            self.limit,
        )
        .fetch_all(conn)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| ObjectEntity {
                member_id: MemberId(row.member_id),
                scope: row.scope,
                key: row.key,
                size_bytes: row.size_bytes,
                created_at: row.created_at,
                stored_at: row.stored_at,
            })
            .collect())
    }
}

/// What the stored objects under a directory hold directly at one name.
#[derive(Debug, Clone)]
pub struct ChildRow {
    /// What follows the directory in their keys, up to the next `/`.
    pub name: String,
    /// Whether a key goes on below the name.
    pub directory: bool,
    /// The size of the object whose key ends at the name; `None` without
    /// one.
    pub size_bytes: Option<i64>,
    /// When that object was stored, UTC.
    pub stored_at: Option<PrimitiveDateTime>,
}

/// What the stored objects of `member` in `scope` hold directly under the
/// directory `prefix` (empty, or ending in `/`): a row a name, by name, for
/// the names sorting after `after`; at most `limit`.
#[derive(Debug, Clone)]
pub struct ListChildren {
    pub member: MemberId,
    pub scope: String,
    pub prefix: String,
    pub after: Option<String>,
    pub limit: i64,
}

impl Query for ListChildren {
    type Effect = Read<ObjectEntity>;
}

impl Execute<PgSource> for ListChildren {
    type Output = Vec<ChildRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListChildren", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            ChildRow,
            "sql/list_children.sql",
            self.member as MemberId,
            self.scope,
            self.prefix,
            self.after,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// The uploads begun before `before` that never finished, oldest first; at
/// most `limit`.
#[derive(Debug, Clone, Copy)]
pub struct ListStaleUploads {
    /// UTC.
    pub before: PrimitiveDateTime,
    pub limit: i64,
}

impl Query for ListStaleUploads {
    type Effect = Read<ObjectEntity>;
}

impl Execute<PgSource> for ListStaleUploads {
    type Output = Vec<ObjectEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListStaleUploads", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            ObjectEntity,
            r#"SELECT "member_id" AS "member_id: MemberId", "scope", "key", "size_bytes",
                   "created_at", "stored_at"
               FROM "service_storage"."object"
               WHERE "stored_at" IS NULL AND "created_at" < $1
               ORDER BY "created_at"
               LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// Restart at `at` the clock of every upload in flight of `member` in
/// `scope` whose key starts with `prefix`, so the stale-upload job leaves
/// them alone; the rows renewed.
#[derive(Debug, Clone)]
pub struct RenewReservations {
    pub member: MemberId,
    pub scope: String,
    pub prefix: String,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for RenewReservations {
    type Effect = Write<ObjectEntity>;
}

impl Execute<PgSource> for RenewReservations {
    type Output = u64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RenewReservations", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query_file!(
            "sql/renew_reservations.sql",
            self.member as MemberId,
            self.scope,
            self.prefix,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected())
    }
}
