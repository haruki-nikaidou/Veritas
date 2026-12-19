//! The connection to the bucket every write and read goes through.

use crate::entities::db::backend::{FindBackend, SECRET_KEY_ASSOCIATED_DATA};
use crate::error::{self, Error};
use crate::utils::key::ObjectKey;
use anyhow::anyhow;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use object_store::aws::AmazonS3Builder;
use object_store::path::Path;
use object_store::{ClientOptions, ObjectStore, ObjectStoreExt, RetryConfig};
use std::sync::Arc;
use std::time::Duration;
use time::PrimitiveDateTime;
use tokio::sync::RwLock;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// What [`connect`] needs to reach a bucket.
pub(crate) struct BucketSettings<'a> {
    pub endpoint: &'a str,
    pub region: &'a str,
    pub bucket: &'a str,
    pub path_style: bool,
    pub access_key_id: &'a str,
    pub secret_access_key: &'a str,
}

/// A client of the bucket `settings` names. Nothing is sent yet.
pub(crate) fn connect(settings: &BucketSettings<'_>) -> Result<Arc<dyn ObjectStore>, Error> {
    let store = AmazonS3Builder::new()
        .with_endpoint(settings.endpoint)
        .with_region(settings.region)
        .with_bucket_name(settings.bucket)
        .with_access_key_id(settings.access_key_id)
        .with_secret_access_key(settings.secret_access_key)
        .with_virtual_hosted_style_request(!settings.path_style)
        // The client options carry `allow_http`: set it on them, since
        // `with_client_options` replaces whatever the builder set before.
        .with_client_options(
            ClientOptions::new()
                .with_allow_http(settings.endpoint.starts_with("http://"))
                .with_timeout(Duration::from_secs(300))
                .with_connect_timeout(Duration::from_secs(5)),
        )
        .with_retry(RetryConfig {
            max_retries: 2,
            retry_timeout: Duration::from_secs(600),
            ..RetryConfig::default()
        })
        .build()
        .map_err(error::backend)?;
    Ok(Arc::new(store))
}

/// Write, read back and delete a probe object: whether the bucket can be
/// used with these settings.
pub(crate) async fn probe(store: &dyn ObjectStore) -> Result<(), Error> {
    const PROBE: &[u8] = b"veritas";
    let path = Path::from_iter(["veritas-probe".to_owned(), Uuid::now_v7().to_string()]);
    store
        .put(&path, PROBE.into())
        .await
        .map_err(error::backend)?;
    let read = store
        .get(&path)
        .await
        .map_err(error::backend)?
        .bytes()
        .await
        .map_err(error::backend)?;
    if read.as_ref() != PROBE {
        return Err(Error::Backend(
            "the bucket returned other bytes than were written".to_owned(),
        ));
    }
    store.delete(&path).await.map_err(error::backend)
}

/// Where the object `key` of `member` in `scope` is in the bucket:
/// `<member>/<scope>/<key>`.
pub(crate) fn object_path(member: MemberId, scope: &str, key: &ObjectKey) -> Path {
    let member = member.0.to_string();
    Path::from_iter(
        [member.as_str(), scope]
            .into_iter()
            .chain(key.as_str().split('/')),
    )
}

/// Everything of `member` in the bucket: `<member>/`.
pub(crate) fn member_prefix(member: MemberId) -> Path {
    Path::from_iter([member.0.to_string()])
}

/// The bucket objects are kept in.
#[derive(Clone)]
pub struct Bucket {
    inner: Arc<Inner>,
}

enum Inner {
    Configured {
        db: Db<PgSource, ReadOnly>,
        secret_key: Option<Arc<Key256>>,
        /// The client of the row last read, by its `updated_at`.
        cache: RwLock<Option<(PrimitiveDateTime, Arc<dyn ObjectStore>)>>,
    },
    Fixed(Arc<dyn ObjectStore>),
}

impl Bucket {
    /// The bucket `service_storage.backend` names; `secret_key` is
    /// `MAILER_SECRET_KEY`. A saved connection is picked up on the next
    /// call.
    pub fn configured(db: Db<PgSource, ReadOnly>, secret_key: Option<Arc<Key256>>) -> Self {
        Self {
            inner: Arc::new(Inner::Configured {
                db,
                secret_key,
                cache: RwLock::new(None),
            }),
        }
    }

    /// `store` whatever the table says: for tests.
    pub fn fixed(store: Arc<dyn ObjectStore>) -> Self {
        Self {
            inner: Arc::new(Inner::Fixed(store)),
        }
    }

    /// The client of the bucket; [`Error::NotConfigured`] without one.
    pub(crate) async fn store(&self) -> Result<Arc<dyn ObjectStore>, Error> {
        let (db, secret_key, cache) = match self.inner.as_ref() {
            Inner::Fixed(store) => return Ok(store.clone()),
            Inner::Configured {
                db,
                secret_key,
                cache,
            } => (db, secret_key, cache),
        };
        let row = db.process(FindBackend).await?.ok_or(Error::NotConfigured)?;
        if let Some((at, store)) = cache.read().await.as_ref()
            && *at == row.updated_at
        {
            return Ok(store.clone());
        }
        let secret_access_key = decrypt_secret(secret_key.as_deref(), &row)?;
        let store = connect(&BucketSettings {
            endpoint: &row.endpoint,
            region: &row.region,
            bucket: &row.bucket,
            path_style: row.path_style,
            access_key_id: &row.access_key_id,
            secret_access_key: &secret_access_key,
        })?;
        *cache.write().await = Some((row.updated_at, store.clone()));
        Ok(store)
    }
}

/// The secret access key of `row`, decrypted with `key`; a missing key or a
/// ciphertext under another key is a configuration error.
pub(crate) fn decrypt_secret(
    key: Option<&Key256>,
    row: &crate::entities::db::backend::BackendEntity,
) -> Result<String, Error> {
    let key = key.ok_or_else(|| {
        base::Error::BusinessPanic(anyhow!(
            "MAILER_SECRET_KEY is unset; it is needed to decrypt the storage bucket's secret key"
        ))
    })?;
    let plain = row
        .secret_access_key_encrypted
        .decrypt(key, SECRET_KEY_ASSOCIATED_DATA)
        .map_err(|error| {
            base::Error::BusinessPanic(anyhow!(
                "the storage bucket's secret key does not decrypt: {error}"
            ))
        })?;
    Ok(plain.as_str().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_is_under_its_member_and_scope() {
        let member = MemberId(Uuid::now_v7());
        let key = ObjectKey::parse("a/b.txt").unwrap();
        assert_eq!(
            object_path(member, "ai_agent", &key).to_string(),
            format!("{}/ai_agent/a/b.txt", member.0)
        );
        assert_eq!(member_prefix(member).to_string(), member.0.to_string());
    }
}
