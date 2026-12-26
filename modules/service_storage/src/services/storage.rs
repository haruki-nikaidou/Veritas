//! `Storage<S>`: what a module that keeps files for members holds.
//!
//! Every operation is unguarded: it is called module to module, on behalf
//! of a member the calling service already checked. A `Storage<S>` reaches
//! only the objects of scope `S`.
//!
//! Objects are immutable: a put charges the member first (failing over its
//! limit), uploads, then marks the object stored. An upload that never
//! finishes stays charged until
//! [`ReleaseStaleUploads`](crate::hooks::stale_uploads::ReleaseStaleUploads)
//! releases it.

use crate::entities::db::object::{
    ConfirmObject, FindObject, ListChildren as ListChildRows, ListObjects as ListObjectRows,
    ObjectEntity, ReleaseObject, ReserveObject,
};
use crate::error::{self, Error};
use crate::scope::{Scope, is_scope_name};
use crate::services::bucket::{Bucket, object_path};
use crate::services::now_utc;
use crate::services::quota::QuotaService;
use crate::utils::key::{ObjectKey, is_directory_prefix, is_key_prefix};
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use object_store::ObjectStoreExt;
use std::marker::PhantomData;
use time::PrimitiveDateTime;
use tokio_stream::StreamExt;
use tracing::Instrument;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The most objects [`ListObjects`], or names [`ListChildren`], returns at
/// once.
pub const MAX_LIST: u32 = 1000;

/// The objects of scope `S` in every member's storage.
pub struct Storage<S: Scope> {
    db: Db<PgSource, ReadWrite>,
    bucket: Bucket,
    quota: QuotaService,
    scope: PhantomData<fn() -> S>,
}

impl<S: Scope> Storage<S> {
    pub const fn new(db: Db<PgSource, ReadWrite>, bucket: Bucket, quota: QuotaService) -> Self {
        // A malformed scope name does not compile.
        const { assert!(is_scope_name(S::NAME)) };
        Self {
            db,
            bucket,
            quota,
            scope: PhantomData,
        }
    }

    fn scope() -> String {
        S::NAME.to_owned()
    }

    /// Forget the object `key` of `member`, giving its bytes back.
    async fn release(&self, member: MemberId, key: &ObjectKey) -> Result<bool, Error> {
        Ok(self
            .db
            .process(ReleaseObject {
                member,
                scope: Self::scope(),
                key: key.as_str().to_owned(),
            })
            .await?)
    }

    async fn find(&self, member: MemberId, key: &ObjectKey) -> Result<Option<ObjectView>, Error> {
        let row = self
            .db
            .process(FindObject {
                member,
                scope: Self::scope(),
                key: key.as_str().to_owned(),
            })
            .await?;
        Ok(row.and_then(ObjectView::stored))
    }
}

impl<S: Scope> Clone for Storage<S> {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
            bucket: self.bucket.clone(),
            quota: self.quota.clone(),
            scope: PhantomData,
        }
    }
}

/// A stored object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectView {
    pub key: ObjectKey,
    pub size_bytes: u64,
    /// UTC.
    pub stored_at: PrimitiveDateTime,
}

impl ObjectView {
    /// `row`, unless its upload has not finished.
    fn stored(row: ObjectEntity) -> Option<Self> {
        Some(Self {
            size_bytes: u64::try_from(row.size_bytes).unwrap_or(0),
            stored_at: row.stored_at?,
            key: ObjectKey::trusted(row.key),
        })
    }
}

/// Charge `size_bytes` to `member` and record `key` in `scope` as an upload
/// in flight since `at`. [`Error::NotConfigured`] without a bucket,
/// [`Error::QuotaExceeded`] over the member's limit, [`Error::KeyTaken`]
/// for a taken key, `NotFound` for an unknown member.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn reserve(
    db: &Db<PgSource, ReadWrite>,
    bucket: &Bucket,
    quota: &QuotaService,
    member: MemberId,
    scope: &str,
    key: &ObjectKey,
    size_bytes: i64,
    at: PrimitiveDateTime,
) -> Result<(), Error> {
    bucket.store().await?;
    let (limit, _) = quota.limit(member).await?;
    let reserved = db
        .process(ReserveObject {
            member,
            scope: scope.to_owned(),
            key: key.as_str().to_owned(),
            size_bytes,
            limit_bytes: i64::try_from(limit).unwrap_or(i64::MAX),
            at,
        })
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(db) if db.is_unique_violation() => Error::KeyTaken,
            sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                base::Error::NotFound.into()
            }
            _ => Error::from(error),
        })?;
    if reserved {
        Ok(())
    } else {
        Err(Error::QuotaExceeded)
    }
}

/// Store `body` as `member`'s object `key`. [`Error::NotConfigured`]
/// without a bucket, [`Error::QuotaExceeded`] over the member's limit,
/// [`Error::KeyTaken`] when the key is taken (delete it first to replace
/// it), `NotFound` for an unknown member, [`Error::Backend`] when the
/// upload fails, which charges nothing.
pub struct PutObject {
    pub member: MemberId,
    pub key: ObjectKey,
    pub body: Bytes,
}

impl<S: Scope> Processor<PutObject> for Storage<S> {
    type Output = ObjectView;
    type Error = Error;

    #[tracing::instrument(name = "Service:PutObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: PutObject) -> Result<ObjectView, Error> {
        let PutObject { member, key, body } = input;
        let size_bytes =
            i64::try_from(body.len()).map_err(|_| Error::from(base::Error::InvalidInput))?;
        let store = self.bucket.store().await?;
        reserve(
            &self.db,
            &self.bucket,
            &self.quota,
            member,
            S::NAME,
            &key,
            size_bytes,
            now_utc(),
        )
        .await?;
        let path = object_path(member, S::NAME, &key);
        let put = store
            .put(&path, body.into())
            .instrument(tracing::info_span!("Bucket:put"))
            .await;
        if let Err(upload) = put {
            if let Err(release) = self.release(member, &key).await {
                tracing::error!(error = %release, "a failed upload stays charged");
            }
            return Err(error::backend(upload));
        }
        let stored_at = now_utc();
        let confirmed = self
            .db
            .process(ConfirmObject {
                member,
                scope: Self::scope(),
                key: key.as_str().to_owned(),
                at: stored_at,
            })
            .await?;
        if !confirmed {
            // Nothing charges the object any longer: the member was purged,
            // the key was deleted, or the stale-upload job took it.
            let _ = store
                .delete(&path)
                .instrument(tracing::info_span!("Bucket:delete"))
                .await;
            return Err(Error::Backend(
                "the upload outlived its reservation".to_owned(),
            ));
        }
        Ok(ObjectView {
            key,
            size_bytes: size_bytes.unsigned_abs(),
            stored_at,
        })
    }
}

/// The body of `member`'s object `key`; `None` if it is not stored.
pub struct GetObject {
    pub member: MemberId,
    pub key: ObjectKey,
}

impl<S: Scope> Processor<GetObject> for Storage<S> {
    type Output = Option<Bytes>;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: GetObject) -> Result<Option<Bytes>, Error> {
        if self.find(input.member, &input.key).await?.is_none() {
            return Ok(None);
        }
        let store = self.bucket.store().await?;
        // The table says it exists: a missing object is the bucket's fault.
        let path = object_path(input.member, S::NAME, &input.key);
        let body = async { store.get(&path).await?.bytes().await }
            .instrument(tracing::info_span!("Bucket:get"))
            .await
            .map_err(error::backend)?;
        Ok(Some(body))
    }
}

/// `member`'s object `key`, if it is stored. Does not reach the bucket.
pub struct StatObject {
    pub member: MemberId,
    pub key: ObjectKey,
}

impl<S: Scope> Processor<StatObject> for Storage<S> {
    type Output = Option<ObjectView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:StatObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: StatObject) -> Result<Option<ObjectView>, Error> {
        self.find(input.member, &input.key).await
    }
}

/// `member`'s stored objects whose key starts with `prefix` (a plain string
/// prefix) and sorts after `after`, by key; 1 to 1000 of them.
/// `InvalidInput` for a prefix no key can start with.
pub struct ListObjects {
    pub member: MemberId,
    pub prefix: String,
    pub after: Option<ObjectKey>,
    pub limit: u32,
}

impl<S: Scope> Processor<ListObjects> for Storage<S> {
    type Output = Vec<ObjectView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListObjects", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: ListObjects) -> Result<Vec<ObjectView>, Error> {
        if !is_key_prefix(&input.prefix) {
            return Err(base::Error::InvalidInput.into());
        }
        let rows = self
            .db
            .process(ListObjectRows {
                member: input.member,
                scope: Self::scope(),
                prefix: input.prefix,
                after: input.after.map(|key| key.as_str().to_owned()),
                limit: i64::from(input.limit.clamp(1, MAX_LIST)),
            })
            .await?;
        Ok(rows.into_iter().filter_map(ObjectView::stored).collect())
    }
}

/// What a member's stored objects hold directly under a directory at one
/// name: an object, a directory, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildView {
    /// What follows the directory in their keys, up to the next `/`.
    pub name: String,
    /// The object whose key ends at the name.
    pub object: Option<ObjectView>,
    /// Whether a key goes on below the name.
    pub directory: bool,
}

/// What `member`'s stored objects hold directly under the directory
/// `prefix` (empty, or a key followed by `/`): a [`ChildView`] a name, by
/// name as bytes, for the names sorting after `after`; 1 to 1000 of them.
/// `InvalidInput` for a prefix that names no directory.
pub struct ListChildren {
    pub member: MemberId,
    pub prefix: String,
    pub after: Option<String>,
    pub limit: u32,
}

impl<S: Scope> Processor<ListChildren> for Storage<S> {
    type Output = Vec<ChildView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListChildren", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: ListChildren) -> Result<Vec<ChildView>, Error> {
        if !is_directory_prefix(&input.prefix) {
            return Err(base::Error::InvalidInput.into());
        }
        let rows = self
            .db
            .process(ListChildRows {
                member: input.member,
                scope: Self::scope(),
                prefix: input.prefix.clone(),
                after: input.after,
                limit: i64::from(input.limit.clamp(1, MAX_LIST)),
            })
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| ChildView {
                object: row.stored_at.map(|stored_at| ObjectView {
                    key: ObjectKey::trusted(format!("{}{}", input.prefix, row.name)),
                    size_bytes: u64::try_from(row.size_bytes.unwrap_or(0)).unwrap_or(0),
                    stored_at,
                }),
                name: row.name,
                directory: row.directory,
            })
            .collect())
    }
}

/// Delete `member`'s object `key`, giving its bytes back; whether it
/// existed. An upload in flight is deleted too.
pub struct DeleteObject {
    pub member: MemberId,
    pub key: ObjectKey,
}

impl<S: Scope> Processor<DeleteObject> for Storage<S> {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: DeleteObject) -> Result<bool, Error> {
        let store = self.bucket.store().await?;
        // The bucket first: a failure in between leaves a row whose retry
        // converges, never an uncharged object nobody can find.
        match store
            .delete(&object_path(input.member, S::NAME, &input.key))
            .instrument(tracing::info_span!("Bucket:delete"))
            .await
        {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
            Err(other) => return Err(error::backend(other)),
        }
        self.release(input.member, &input.key).await
    }
}

/// Delete `member`'s stored objects whose key starts with `prefix` (a plain
/// string prefix), giving their bytes back; whether there was any. An
/// upload in flight stays. `InvalidInput` for a prefix no key can start
/// with.
pub struct DeleteObjects {
    pub member: MemberId,
    pub prefix: String,
}

impl<S: Scope> Processor<DeleteObjects> for Storage<S> {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteObjects", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: DeleteObjects) -> Result<bool, Error> {
        if !is_key_prefix(&input.prefix) {
            return Err(base::Error::InvalidInput.into());
        }
        let mut any = false;
        loop {
            let rows = self
                .db
                .process(ListObjectRows {
                    member: input.member,
                    scope: Self::scope(),
                    prefix: input.prefix.clone(),
                    after: None,
                    limit: i64::from(MAX_LIST),
                })
                .await?;
            if rows.is_empty() {
                return Ok(any);
            }
            any = true;
            let keys: Vec<ObjectKey> = rows
                .into_iter()
                .map(|row| ObjectKey::trusted(row.key))
                .collect();
            // The bucket first, as for one object, and in one request where
            // the bucket takes many keys. It is asked for only now: without
            // one nothing is stored, and there is nothing to refuse.
            let store = self.bucket.store().await?;
            let locations: Vec<object_store::Result<object_store::path::Path>> = keys
                .iter()
                .map(|key| Ok(object_path(input.member, S::NAME, key)))
                .collect();
            let mut deleted = store.delete_stream(Box::pin(tokio_stream::iter(locations)));
            async {
                while let Some(done) = deleted.next().await {
                    match done {
                        Ok(_) | Err(object_store::Error::NotFound { .. }) => {}
                        Err(other) => return Err(error::backend(other)),
                    }
                }
                Ok::<(), Error>(())
            }
            .instrument(tracing::info_span!("Bucket:delete"))
            .await?;
            for key in &keys {
                self.release(input.member, key).await?;
            }
        }
    }
}
