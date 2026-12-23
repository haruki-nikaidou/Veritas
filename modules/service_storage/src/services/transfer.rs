//! `TransferService`: objects a program on another machine uploads or
//! downloads itself, copies inside the bucket, and reads of objects too
//! large to hold in memory.
//!
//! The server reserves an object ([`ReserveUpload`]) and hands the program
//! the object's path in the bucket; the program uploads it with its own
//! key; the server confirms it ([`ConfirmUpload`]), checking its size in
//! the bucket. Programs never learn how keys are laid out.
//!
//! Every operation is unguarded, like [`Storage`](super::storage::Storage)'s:
//! a [`Location`] is built only from a redeemed grant, which the member
//! issued.

use crate::entities::db::object::{
    ConfirmObject, FindObject, ListObjects as ListObjectRows, ReleaseObject, RenewReservations,
};
use crate::error::{self, Error};
use crate::services::bucket::{Bucket, object_path};
use crate::services::now_utc;
use crate::services::quota::QuotaService;
use crate::services::storage::{ObjectView, reserve};
use crate::utils::key::ObjectKey;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use object_store::path::Path;
use object_store::{GetOptions, ObjectStore, ObjectStoreExt};
use std::sync::Arc;
use tracing::Instrument;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The most objects [`LocateObjects`] returns.
pub const MAX_LOCATED: usize = 5000;

/// Rows read per page while locating a directory.
const LOCATE_PAGE: i64 = 1000;

/// How much of an object one request of an [`ObjectReader`] asks for.
pub const READ_PART_BYTES: u64 = 8 * 1024 * 1024;

/// Where a redeemed grant points. Build one only from
/// [`RedeemGrant`](super::grant::RedeemGrant) or from a row that stored its
/// result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub member: MemberId,
    pub scope: String,
    /// The file's key, or the directory's key prefix: empty or ending in `/`.
    pub base: String,
    pub directory: bool,
}

impl Location {
    /// The key of `rel` under this location: a file location takes only
    /// the empty `rel` (the file itself), a directory only a non-empty one.
    /// `InvalidInput` for anything else, or a key that cannot be stored.
    pub fn key(&self, rel: &str) -> Result<ObjectKey, base::Error> {
        match (self.directory, rel.is_empty()) {
            (false, true) => ObjectKey::parse(self.base.clone()),
            (true, false) => ObjectKey::parse(format!("{}{rel}", self.base)),
            _ => Err(base::Error::InvalidInput),
        }
    }
}

/// An object reserved for a program to upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    pub key: ObjectKey,
    /// Where the program puts it in the bucket.
    pub bucket_path: String,
}

/// A stored object under a location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// Under a directory location, the key without its prefix; for a file
    /// location, the file's name.
    pub rel: String,
    pub size_bytes: u64,
    /// Where a program reads it in the bucket.
    pub bucket_path: String,
}

/// Reserves, confirms, lists and copies objects for programs that move
/// them themselves.
#[derive(Clone)]
pub struct TransferService {
    db: Db<PgSource, ReadWrite>,
    bucket: Bucket,
    quota: QuotaService,
}

impl TransferService {
    pub const fn new(db: Db<PgSource, ReadWrite>, bucket: Bucket, quota: QuotaService) -> Self {
        Self { db, bucket, quota }
    }

    async fn find(
        &self,
        member: MemberId,
        scope: &str,
        key: &ObjectKey,
    ) -> Result<Option<crate::entities::db::object::ObjectEntity>, Error> {
        Ok(self
            .db
            .process(FindObject {
                member,
                scope: scope.to_owned(),
                key: key.as_str().to_owned(),
            })
            .await?)
    }

    /// Delete the object at `key` from the bucket (gone already is fine),
    /// then forget it; whether its row existed.
    async fn delete(&self, member: MemberId, scope: &str, key: &ObjectKey) -> Result<bool, Error> {
        let store = self.bucket.store().await?;
        match store
            .delete(&object_path(member, scope, key))
            .instrument(tracing::info_span!("Bucket:delete"))
            .await
        {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
            Err(other) => return Err(error::backend(other)),
        }
        Ok(self
            .db
            .process(ReleaseObject {
                member,
                scope: scope.to_owned(),
                key: key.as_str().to_owned(),
            })
            .await?)
    }
}

/// Reserve `rel` under `location` for `size_bytes`, charging the member;
/// the program then uploads it to the reservation's `bucket_path`. Fails as
/// [`PutObject`](super::storage::PutObject) does before its upload.
pub struct ReserveUpload {
    pub location: Location,
    pub rel: String,
    pub size_bytes: u64,
}

impl Processor<ReserveUpload> for TransferService {
    type Output = Reservation;
    type Error = Error;

    #[tracing::instrument(name = "Service:ReserveUpload", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: ReserveUpload) -> Result<Reservation, Error> {
        let ReserveUpload {
            location,
            rel,
            size_bytes,
        } = input;
        let key = location.key(&rel)?;
        let size = i64::try_from(size_bytes).map_err(|_| base::Error::InvalidInput)?;
        reserve(
            &self.db,
            &self.bucket,
            &self.quota,
            location.member,
            &location.scope,
            &key,
            size,
            now_utc(),
        )
        .await?;
        let bucket_path = object_path(location.member, &location.scope, &key).to_string();
        Ok(Reservation { key, bucket_path })
    }
}

/// Mark a reserved upload stored, once the bucket holds it with the
/// reserved size. `NotFound` without a reservation; a missing object or one
/// of another size is deleted, released and reported as
/// [`Error::Backend`]. Confirming a stored object again returns it.
pub struct ConfirmUpload {
    pub location: Location,
    pub rel: String,
}

impl Processor<ConfirmUpload> for TransferService {
    type Output = ObjectView;
    type Error = Error;

    #[tracing::instrument(name = "Service:ConfirmUpload", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: ConfirmUpload) -> Result<ObjectView, Error> {
        let ConfirmUpload { location, rel } = input;
        let key = location.key(&rel)?;
        let member = location.member;
        let row = self
            .find(member, &location.scope, &key)
            .await?
            .ok_or(base::Error::NotFound)?;
        let size_bytes = u64::try_from(row.size_bytes).unwrap_or(0);
        if let Some(stored_at) = row.stored_at {
            return Ok(ObjectView {
                key,
                size_bytes,
                stored_at,
            });
        }
        let store = self.bucket.store().await?;
        let path = object_path(member, &location.scope, &key);
        let head = store
            .head(&path)
            .instrument(tracing::info_span!("Bucket:head"))
            .await;
        let complete = match head {
            Ok(meta) => meta.size == size_bytes,
            Err(object_store::Error::NotFound { .. }) => false,
            Err(other) => return Err(error::backend(other)),
        };
        if !complete {
            self.delete(member, &location.scope, &key).await?;
            return Err(Error::Backend(
                "the upload is missing or has another size".to_owned(),
            ));
        }
        let stored_at = now_utc();
        let confirmed = self
            .db
            .process(ConfirmObject {
                member,
                scope: location.scope.clone(),
                key: key.as_str().to_owned(),
                at: stored_at,
            })
            .await?;
        if !confirmed {
            return Err(base::Error::NotFound.into());
        }
        Ok(ObjectView {
            key,
            size_bytes,
            stored_at,
        })
    }
}

/// Restart the clock of every upload in flight under `location`, so a long
/// upload is not taken for a dead one; the reservations renewed.
pub struct RenewUploads {
    pub location: Location,
}

impl Processor<RenewUploads> for TransferService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:RenewUploads", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: RenewUploads) -> Result<u64, Error> {
        let Location {
            member,
            scope,
            base,
            ..
        } = input.location;
        // A file location's base renews the uploads whose key starts with
        // it too: harmless, they are in flight as well.
        Ok(self
            .db
            .process(RenewReservations {
                member,
                scope,
                prefix: base,
                at: now_utc(),
            })
            .await?)
    }
}

/// Delete a reserved or stored object under `location` and give its bytes
/// back; whether it existed.
pub struct ReleaseUpload {
    pub location: Location,
    pub rel: String,
}

impl Processor<ReleaseUpload> for TransferService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:ReleaseUpload", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: ReleaseUpload) -> Result<bool, Error> {
        let key = input.location.key(&input.rel)?;
        self.delete(input.location.member, &input.location.scope, &key)
            .await
    }
}

/// The stored objects at `location`: the file, or every object under the
/// directory, by key. `NotFound` for a file that is not stored,
/// `InvalidInput` for a directory of over [`MAX_LOCATED`] objects.
pub struct LocateObjects {
    pub location: Location,
}

impl Processor<LocateObjects> for TransferService {
    type Output = Vec<Located>;
    type Error = Error;

    #[tracing::instrument(name = "Service:LocateObjects", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: LocateObjects) -> Result<Vec<Located>, Error> {
        let location = input.location;
        let member = location.member;
        if !location.directory {
            let key = location.key("")?;
            let row = self
                .find(member, &location.scope, &key)
                .await?
                .filter(|row| row.stored_at.is_some())
                .ok_or(base::Error::NotFound)?;
            let rel = key
                .as_str()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            return Ok(vec![Located {
                rel,
                size_bytes: u64::try_from(row.size_bytes).unwrap_or(0),
                bucket_path: object_path(member, &location.scope, &key).to_string(),
            }]);
        }
        let mut located = Vec::new();
        let mut after = None;
        loop {
            let rows = self
                .db
                .process(ListObjectRows {
                    member,
                    scope: location.scope.clone(),
                    prefix: location.base.clone(),
                    after: after.take(),
                    limit: LOCATE_PAGE,
                })
                .await?;
            let Some(last) = rows.last() else {
                return Ok(located);
            };
            after = Some(last.key.clone());
            for row in rows {
                if located.len() >= MAX_LOCATED {
                    return Err(base::Error::InvalidInput.into());
                }
                let rel = row
                    .key
                    .strip_prefix(location.base.as_str())
                    .unwrap_or(&row.key)
                    .to_owned();
                let key = ObjectKey::trusted(row.key);
                located.push(Located {
                    rel,
                    size_bytes: u64::try_from(row.size_bytes).unwrap_or(0),
                    bucket_path: object_path(member, &location.scope, &key).to_string(),
                });
            }
        }
    }
}

/// Copy `member`'s stored object `from` in `from_scope` to `to` in
/// `to_scope` inside the bucket, replacing what `to` held (objects are
/// write-once) and charging the copy. `NotFound` when the source is not
/// stored; a backend that refuses the copy, as some do for very large
/// objects, is [`Error::Backend`].
pub struct CopyObject {
    pub member: MemberId,
    pub from_scope: &'static str,
    pub from: ObjectKey,
    pub to_scope: &'static str,
    pub to: ObjectKey,
}

impl Processor<CopyObject> for TransferService {
    type Output = ObjectView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CopyObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: CopyObject) -> Result<ObjectView, Error> {
        let CopyObject {
            member,
            from_scope,
            from,
            to_scope,
            to,
        } = input;
        let source = self
            .find(member, from_scope, &from)
            .await?
            .filter(|row| row.stored_at.is_some())
            .ok_or(base::Error::NotFound)?;
        let store = self.bucket.store().await?;
        if self.find(member, to_scope, &to).await?.is_some() {
            self.delete(member, to_scope, &to).await?;
        }
        reserve(
            &self.db,
            &self.bucket,
            &self.quota,
            member,
            to_scope,
            &to,
            source.size_bytes,
            now_utc(),
        )
        .await?;
        let copied = store
            .copy(
                &object_path(member, from_scope, &from),
                &object_path(member, to_scope, &to),
            )
            .instrument(tracing::info_span!("Bucket:copy"))
            .await;
        if let Err(copy) = copied {
            if let Err(release) = self.delete(member, to_scope, &to).await {
                tracing::error!(error = %release, "a failed copy stays charged");
            }
            return Err(error::backend(copy));
        }
        let stored_at = now_utc();
        let confirmed = self
            .db
            .process(ConfirmObject {
                member,
                scope: to_scope.to_owned(),
                key: to.as_str().to_owned(),
                at: stored_at,
            })
            .await?;
        if !confirmed {
            let _ = store
                .delete(&object_path(member, to_scope, &to))
                .instrument(tracing::info_span!("Bucket:delete"))
                .await;
            return Err(Error::Backend(
                "the copy outlived its reservation".to_owned(),
            ));
        }
        Ok(ObjectView {
            key: to,
            size_bytes: u64::try_from(source.size_bytes).unwrap_or(0),
            stored_at,
        })
    }
}

/// Copy the stored file at `location` to `path` of another bucket, a part
/// at a time; the bytes copied. `NotFound` for a directory location or a
/// file that is not stored.
pub struct SendObject {
    pub location: Location,
    pub to: std::sync::Arc<dyn object_store::ObjectStore>,
    pub path: object_store::path::Path,
    /// Gets the bytes copied since its last call.
    pub moved: std::sync::Arc<dyn Fn(u64) + Send + Sync>,
}

impl Processor<SendObject> for TransferService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:SendObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: SendObject) -> Result<u64, Error> {
        let SendObject {
            location,
            to,
            path,
            moved,
        } = input;
        if location.directory {
            return Err(base::Error::NotFound.into());
        }
        let key = location.key("")?;
        self.find(location.member, &location.scope, &key)
            .await?
            .filter(|row| row.stored_at.is_some())
            .ok_or(base::Error::NotFound)?;
        let stream = self
            .bucket
            .store()
            .await?
            .get(&object_path(location.member, &location.scope, &key))
            .instrument(tracing::info_span!("Bucket:get"))
            .await
            .map_err(error::backend)?
            .into_stream();
        bucket_client::upload_stream(to.as_ref(), &path, stream, moved.as_ref())
            .await
            .map_err(error::backend)
    }
}

/// Read `member`'s stored object `key` in `scope`, whatever its size, a part
/// at a time. `NotFound` when it is not stored.
pub struct OpenObject {
    pub member: MemberId,
    pub scope: &'static str,
    pub key: ObjectKey,
}

impl Processor<OpenObject> for TransferService {
    type Output = ObjectReader;
    type Error = Error;

    #[tracing::instrument(name = "Service:OpenObject", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: OpenObject) -> Result<ObjectReader, Error> {
        self.open(input.member, input.scope, &input.key).await
    }
}

/// Read the stored file at `location` as [`OpenObject`] does. `NotFound`
/// for a directory location or a file that is not stored.
pub struct OpenLocated {
    pub location: Location,
}

impl Processor<OpenLocated> for TransferService {
    type Output = ObjectReader;
    type Error = Error;

    #[tracing::instrument(name = "Service:OpenLocated", skip_all, err, fields(identity = %rebac::Subject::Member(input.location.member.0)))]
    async fn process(&self, input: OpenLocated) -> Result<ObjectReader, Error> {
        let location = input.location;
        if location.directory {
            return Err(base::Error::NotFound.into());
        }
        let key = location.key("")?;
        self.open(location.member, &location.scope, &key).await
    }
}

impl TransferService {
    /// A reader at the start of the stored object `key`; `NotFound` when it
    /// is not stored.
    async fn open(
        &self,
        member: MemberId,
        scope: &str,
        key: &ObjectKey,
    ) -> Result<ObjectReader, Error> {
        let row = self
            .find(member, scope, key)
            .await?
            .filter(|row| row.stored_at.is_some())
            .ok_or(base::Error::NotFound)?;
        Ok(ObjectReader {
            store: self.bucket.store().await?,
            path: object_path(member, scope, key),
            size_bytes: u64::try_from(row.size_bytes).unwrap_or(0),
            offset: 0,
            e_tag: None,
        })
    }
}

/// A stored object being read from its start. Each part is a request of its
/// own, so however slowly the parts are taken, no request to the bucket
/// waits, and none runs into the client's timeout.
pub struct ObjectReader {
    store: Arc<dyn ObjectStore>,
    path: Path,
    size_bytes: u64,
    /// Where the next part starts.
    offset: u64,
    /// The first part's: every part must be of the same object.
    e_tag: Option<String>,
}

impl ObjectReader {
    /// The whole object's size.
    pub const fn size_bytes(&self) -> u64 {
        self.size_bytes
    }

    /// The next part, of at most [`READ_PART_BYTES`]; `None` after the last.
    /// [`Error::Backend`] also when the object was replaced since the first.
    pub async fn next(&mut self) -> Result<Option<Bytes>, Error> {
        if self.offset >= self.size_bytes {
            return Ok(None);
        }
        let end = self
            .offset
            .saturating_add(READ_PART_BYTES)
            .min(self.size_bytes);
        let options = GetOptions::new().with_range(Some(self.offset..end));
        let (meta, body) = async {
            let part = self.store.get_opts(&self.path, options).await?;
            let meta = part.meta.clone();
            Ok::<_, object_store::Error>((meta, part.bytes().await?))
        }
        .instrument(tracing::info_span!("Bucket:get"))
        .await
        .map_err(error::backend)?;
        if self.offset == 0 {
            self.e_tag = meta.e_tag;
        } else if self.e_tag != meta.e_tag {
            return Err(Error::Backend(
                "the object was replaced while it was read".to_owned(),
            ));
        }
        if meta.size != self.size_bytes {
            return Err(Error::Backend(
                "the object has another size than was stored".to_owned(),
            ));
        }
        self.offset = end;
        Ok(Some(body))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn location(base: &str, directory: bool) -> Location {
        Location {
            member: MemberId(Uuid::nil()),
            scope: "test".to_owned(),
            base: base.to_owned(),
            directory,
        }
    }

    #[test]
    fn a_file_location_names_only_its_file() {
        let file = location("a/b.txt", false);
        assert_eq!(file.key("").unwrap().as_str(), "a/b.txt");
        assert!(file.key("c").is_err());
    }

    #[test]
    fn a_directory_location_names_what_is_under_it() {
        let dir = location("a/", true);
        assert_eq!(dir.key("b/c.txt").unwrap().as_str(), "a/b/c.txt");
        assert!(dir.key("").is_err());
        assert!(dir.key("../x").is_err());
        assert!(dir.key("b/../../x").is_err());
        let root = location("", true);
        assert_eq!(root.key("x").unwrap().as_str(), "x");
    }
}
