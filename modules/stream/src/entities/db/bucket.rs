//! The `stream.bucket` table: the platform's own S3-compatible bucket. At
//! most one row; without one, nothing can be submitted or played.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use type_safe_data::encryption::{DefaultSymmetricEncryption, EncryptedString};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// The bucket's secret access key, encrypted under `MAILER_SECRET_KEY`.
pub type SecretKey = EncryptedString<DefaultSymmetricEncryption>;

/// Associated data of the encrypted secret access key.
pub const SECRET_KEY_ASSOCIATED_DATA: &[u8] = b"stream.bucket.secret_access_key";

/// The row of `stream.bucket`.
#[derive(Debug, Clone)]
pub struct BucketEntity {
    /// http or https, without the bucket and without a trailing `/`.
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// `true`: `<endpoint>/<bucket>/<key>`; `false`:
    /// `<bucket>.<endpoint host>/<key>`.
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key_encrypted: SecretKey,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for BucketEntity {}

/// The bucket, if one is set.
#[derive(Debug, Clone, Copy)]
pub struct FindBucket;

impl Query for FindBucket {
    type Effect = Read<BucketEntity>;
}

impl Execute<PgSource> for FindBucket {
    type Output = Option<BucketEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindBucket", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            BucketEntity,
            r#"SELECT "endpoint", "region", "bucket", "path_style", "access_key_id",
                   "secret_access_key_encrypted" AS "secret_access_key_encrypted: SecretKey",
                   "updated_at"
               FROM "stream"."bucket""#,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set the bucket at `at`, replacing any.
#[derive(Debug)]
pub struct UpsertBucket {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key: SecretKey,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertBucket {
    type Effect = Write<BucketEntity>;
}

impl Execute<PgSource> for UpsertBucket {
    type Output = BucketEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertBucket", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            BucketEntity,
            r#"INSERT INTO "stream"."bucket"
                   ("endpoint", "region", "bucket", "path_style", "access_key_id",
                    "secret_access_key_encrypted", "updated_at")
               VALUES ($1, $2, $3, $4, $5, $6, $7)
               ON CONFLICT ("id") DO UPDATE SET "endpoint" = EXCLUDED."endpoint",
                   "region" = EXCLUDED."region", "bucket" = EXCLUDED."bucket",
                   "path_style" = EXCLUDED."path_style",
                   "access_key_id" = EXCLUDED."access_key_id",
                   "secret_access_key_encrypted" = EXCLUDED."secret_access_key_encrypted",
                   "updated_at" = EXCLUDED."updated_at"
               RETURNING "endpoint", "region", "bucket", "path_style", "access_key_id",
                   "secret_access_key_encrypted" AS "secret_access_key_encrypted: SecretKey",
                   "updated_at""#,
            self.endpoint,
            self.region,
            self.bucket,
            self.path_style,
            self.access_key_id,
            self.secret_access_key as SecretKey,
            self.at,
        )
        .fetch_one(conn)
        .await
    }
}
