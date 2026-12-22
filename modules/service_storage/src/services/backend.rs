//! `BackendService`: the bucket's connection settings.

use crate::entities::db::backend::{
    BackendEntity, FindBackend, SECRET_KEY_ASSOCIATED_DATA, SecretKey, UpsertBackend,
};
use crate::error::Error;
use crate::services::bucket::{connect, decrypt_secret, probe};
use crate::services::{ManageGuard, now_utc};
use anyhow::anyhow;
use kanau::processor::Processor;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use url::Url;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The longest region, bucket and access key ID, in bytes.
const MAX_FIELD_BYTES: usize = 255;
/// The longest secret access key, in bytes.
const MAX_SECRET_BYTES: usize = 4096;

/// Reads and sets the bucket.
#[derive(Clone)]
pub struct BackendService {
    db: Db<PgSource, ReadWrite>,
    secret_key: Option<Arc<Key256>>,
}

impl BackendService {
    /// `secret_key` is `MAILER_SECRET_KEY`; `None` while it is unset, which
    /// refuses to store a secret access key.
    pub const fn new(db: Db<PgSource, ReadWrite>, secret_key: Option<Arc<Key256>>) -> Self {
        Self { db, secret_key }
    }

    fn key(&self) -> Result<&Key256, Error> {
        Ok(self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed to store the storage bucket's secret key"
            ))
        })?)
    }
}

/// The bucket, as administrators see it: without its secret key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackendView {
    /// `false`: nothing can be stored and the other fields are empty.
    pub configured: bool,
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub path_style: bool,
    pub access_key_id: String,
}

impl From<Option<BackendEntity>> for BackendView {
    fn from(row: Option<BackendEntity>) -> Self {
        row.map_or_else(Self::default, |row| Self {
            configured: true,
            endpoint: row.endpoint,
            region: row.region,
            bucket: row.bucket,
            path_style: row.path_style,
            access_key_id: row.access_key_id,
        })
    }
}

/// The bucket.
pub struct GetBackend {
    pub guard: ManageGuard,
}

impl Processor<GetBackend> for BackendService {
    type Output = BackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetBackend) -> Result<BackendView, Error> {
        Ok(self.db.process(FindBackend).await?.into())
    }
}

/// A trimmed field of 1 to 255 bytes; `InvalidInput` otherwise.
fn field(text: &str) -> Result<String, Error> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_FIELD_BYTES {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(text.to_owned())
}

/// Set the bucket, after writing, reading back and deleting a probe object
/// in it. `secret_access_key: None` or empty keeps the stored key.
/// `InvalidInput` for an endpoint that is not http(s), an empty or overlong
/// field, or no secret key given and none stored; [`Error::Backend`] when
/// the probe fails, which stores nothing.
pub struct SetBackend {
    pub guard: ManageGuard,
    pub endpoint: Url,
    pub region: String,
    pub bucket: String,
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key: Option<String>,
}

impl Processor<SetBackend> for BackendService {
    type Output = BackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetBackend) -> Result<BackendView, Error> {
        if !matches!(input.endpoint.scheme(), "http" | "https") {
            return Err(base::Error::InvalidInput.into());
        }
        let region = field(&input.region)?;
        let bucket = field(&input.bucket)?;
        let access_key_id = field(&input.access_key_id)?;
        // `Url` keeps a trailing `/` on a bare host; the client appends its
        // own path.
        let endpoint = input.endpoint.as_str().trim_end_matches('/').to_owned();
        let given = input
            .secret_access_key
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        if given.is_some_and(|text| text.len() > MAX_SECRET_BYTES) {
            return Err(base::Error::InvalidInput.into());
        }
        let key = self.key()?;
        let (secret_access_key, encrypted) = match given {
            Some(text) => (text.to_owned(), None),
            None => {
                let row = self
                    .db
                    .process(FindBackend)
                    .await?
                    .ok_or(base::Error::InvalidInput)?;
                (
                    decrypt_secret(Some(key), &row)?,
                    Some(row.secret_access_key_encrypted),
                )
            }
        };
        let store = connect(&bucket_client::BucketSettings {
            endpoint: endpoint.clone(),
            region: region.clone(),
            bucket: bucket.clone(),
            path_style: input.path_style,
            access_key_id: access_key_id.clone(),
            secret_access_key: secret_access_key.clone(),
        })?;
        probe(store.as_ref()).await?;
        let secret_access_key = match encrypted {
            Some(encrypted) => encrypted,
            None => SecretKey::encrypt(key, &secret_access_key, SECRET_KEY_ASSOCIATED_DATA)
                .map_err(|error| base::Error::Io(error.into()))?,
        };
        let row = self
            .db
            .process(UpsertBackend {
                endpoint,
                region,
                bucket,
                path_style: input.path_style,
                access_key_id,
                secret_access_key,
                at: now_utc(),
            })
            .await?;
        Ok(Some(row).into())
    }
}
