//! The platform bucket and where things are kept in it:
//!
//! - `incoming/<submission id>`: a submitted file, until it ends;
//! - `media/<submission id>/<track>.m4s` and `.m3u8`: a packaged video, and
//!   its `thumbnail.jpg`;
//! - `subtitles/<subtitle id>.vtt`: a subtitle file;
//! - `covers/<cover id>`: a title's cover.

use crate::entities::db::bucket::{BucketEntity, FindBucket, SECRET_KEY_ASSOCIATED_DATA};
use crate::error::{self, Error};
use anyhow::anyhow;
use bytes::Bytes;
use kanau::processor::Processor;
use object_store::path::Path;
use object_store::signer::Signer;
use object_store::{ObjectStore, ObjectStoreExt};
use std::sync::Arc;
use time::PrimitiveDateTime;
use tokio::sync::RwLock;
use tokio_stream::StreamExt;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// A client of the platform bucket, which also signs URLs of its objects.
#[derive(Clone)]
pub struct Platform {
    pub store: Arc<dyn ObjectStore>,
    pub signer: Arc<dyn Signer>,
}

/// The platform bucket `stream.bucket` names.
#[derive(Clone)]
pub struct PlatformBucket {
    inner: Arc<Inner>,
}

enum Inner {
    Configured {
        db: Db<PgSource, ReadOnly>,
        secret_key: Option<Arc<Key256>>,
        /// The client of the row last read, by its `updated_at`.
        cache: RwLock<Option<(PrimitiveDateTime, Platform)>>,
    },
    Fixed(Platform),
}

impl PlatformBucket {
    /// The bucket `stream.bucket` names; `secret_key` is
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

    /// `store` and `signer` whatever the table says: for tests.
    pub fn fixed(store: Arc<dyn ObjectStore>, signer: Arc<dyn Signer>) -> Self {
        Self {
            inner: Arc::new(Inner::Fixed(Platform { store, signer })),
        }
    }

    /// The client of the bucket; [`Error::NotConfigured`] without one.
    pub(crate) async fn platform(&self) -> Result<Platform, Error> {
        let (db, secret_key, cache) = match self.inner.as_ref() {
            Inner::Fixed(platform) => return Ok(platform.clone()),
            Inner::Configured {
                db,
                secret_key,
                cache,
            } => (db, secret_key, cache),
        };
        let row = db.process(FindBucket).await?.ok_or(Error::NotConfigured)?;
        if let Some((at, platform)) = cache.read().await.as_ref()
            && *at == row.updated_at
        {
            return Ok(platform.clone());
        }
        let secret_access_key = decrypt_secret(secret_key.as_deref(), &row)?;
        let s3 = bucket_client::connect_s3(&bucket_client::BucketSettings {
            endpoint: row.endpoint.clone(),
            region: row.region.clone(),
            bucket: row.bucket.clone(),
            path_style: row.path_style,
            access_key_id: row.access_key_id.clone(),
            secret_access_key,
        })
        .map_err(error::backend)?;
        let platform = Platform {
            store: s3.clone(),
            signer: s3,
        };
        *cache.write().await = Some((row.updated_at, platform.clone()));
        Ok(platform)
    }
}

/// The secret access key of `row`, decrypted with `key`; a missing key or a
/// ciphertext under another key is a configuration error.
pub(crate) fn decrypt_secret(key: Option<&Key256>, row: &BucketEntity) -> Result<String, Error> {
    let key = key.ok_or_else(|| {
        base::Error::BusinessPanic(anyhow!(
            "MAILER_SECRET_KEY is unset; it is needed to decrypt the platform bucket's secret key"
        ))
    })?;
    let plain = row
        .secret_access_key_encrypted
        .decrypt(key, SECRET_KEY_ASSOCIATED_DATA)
        .map_err(|error| {
            base::Error::BusinessPanic(anyhow!(
                "the platform bucket's secret key does not decrypt: {error}"
            ))
        })?;
    Ok(plain.as_str().to_owned())
}

/// Where submission `submission`'s file is while it is processed:
/// `incoming/<id>`.
pub(crate) fn incoming_path(submission: Uuid) -> Path {
    Path::from_iter(["incoming".to_owned(), submission.to_string()])
}

/// Where the agent puts submission `submission`'s HLS files:
/// `media/<id>/`.
pub(crate) fn media_prefix(submission: Uuid) -> String {
    format!("media/{submission}/")
}

/// The HLS file `file` of submission `submission`: `media/<id>/<file>`.
pub(crate) fn media_path(submission: Uuid, file: &str) -> Path {
    Path::from_iter(["media".to_owned(), submission.to_string(), file.to_owned()])
}

/// Where subtitle `subtitle` is: `subtitles/<id>.vtt`.
pub(crate) fn subtitle_path(subtitle: Uuid) -> Path {
    Path::from_iter(["subtitles".to_owned(), format!("{subtitle}.vtt")])
}

/// Where cover `cover` is: `covers/<id>`.
pub(crate) fn cover_path(cover: Uuid) -> Path {
    Path::from_iter(["covers".to_owned(), cover.to_string()])
}

/// The bytes of the object `path`.
#[tracing::instrument(name = "Bucket:ReadObject", skip_all, err)]
pub(crate) async fn read_object(store: &dyn ObjectStore, path: &Path) -> Result<Bytes, Error> {
    store
        .get(path)
        .await
        .map_err(error::backend)?
        .bytes()
        .await
        .map_err(error::backend)
}

/// Delete `path`; one that is gone already is fine.
#[tracing::instrument(name = "Bucket:DeleteObject", skip_all, err)]
pub(crate) async fn delete_object(store: &dyn ObjectStore, path: &Path) -> Result<(), Error> {
    match store.delete(path).await {
        Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
        Err(other) => Err(error::backend(other)),
    }
}

/// Delete every HLS file and the thumbnail of submission `submission`.
#[tracing::instrument(name = "Bucket:DeleteMedia", skip_all, err, fields(submission = %submission))]
pub(crate) async fn delete_media(store: &dyn ObjectStore, submission: Uuid) -> Result<(), Error> {
    let prefix = Path::from_iter(["media".to_owned(), submission.to_string()]);
    let mut listed = store.list(Some(&prefix));
    let mut paths = Vec::new();
    while let Some(object) = listed.next().await {
        paths.push(object.map_err(error::backend)?.location);
    }
    for path in paths {
        delete_object(store, &path).await?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use object_store::memory::InMemory;

    #[test]
    fn keys_are_laid_out_by_id() {
        let id = Uuid::now_v7();
        assert_eq!(incoming_path(id).to_string(), format!("incoming/{id}"));
        assert_eq!(
            media_path(id, "audio-0.m4s").to_string(),
            format!("{}audio-0.m4s", media_prefix(id))
        );
        assert_eq!(subtitle_path(id).to_string(), format!("subtitles/{id}.vtt"));
        assert_eq!(cover_path(id).to_string(), format!("covers/{id}"));
    }

    #[tokio::test]
    async fn only_the_submissions_media_is_deleted() {
        let store = InMemory::new();
        let (gone, kept) = (Uuid::now_v7(), Uuid::now_v7());
        for path in [
            media_path(gone, "video.m4s"),
            media_path(gone, "video.m3u8"),
            media_path(kept, "video.m4s"),
        ] {
            store.put(&path, b"x".as_slice().into()).await.unwrap();
        }
        delete_media(&store, gone).await.unwrap();
        delete_object(&store, &incoming_path(gone)).await.unwrap();
        let left: Vec<String> = store
            .list(None)
            .map(|object| object.unwrap().location.to_string())
            .collect()
            .await;
        assert_eq!(left, [media_path(kept, "video.m4s").to_string()]);
    }
}
