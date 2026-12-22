//! Covers of titles, more operations of
//! [`LibraryService`](super::library::LibraryService). A cover is stored as
//! received in the platform bucket, under an ID of its own that a new cover
//! never reuses, and served through the web app.

use crate::entities::db::title::{FindTitleByCover, SetTitleCover, TitleEntity, TitleId};
use crate::error::{self, Error};
use crate::services::bucket::{cover_path, delete_object, read_object};
use crate::services::library::LibraryService;
use crate::services::{BaseGuard, ManageGuard};
use crate::utils::metadata::sniff_image;
use bytes::Bytes;
use kanau::processor::Processor;
use object_store::ObjectStoreExt;
use uuid::Uuid;

/// The largest cover: 2 MiB.
pub const MAX_COVER_BYTES: usize = 2 * 1024 * 1024;

impl LibraryService {
    /// Make `data` the cover of `title`, replacing any. [`Error::TooLarge`]
    /// over 2 MiB, [`Error::NotAnImage`] unless JPEG, PNG or WebP,
    /// `NotFound` for an unknown title.
    pub(crate) async fn store_cover(&self, title: TitleId, data: Bytes) -> Result<(), Error> {
        if data.len() > MAX_COVER_BYTES {
            return Err(Error::TooLarge);
        }
        let format = sniff_image(&data).ok_or(Error::NotAnImage)?;
        let old = self.title(title).await?.cover_id;
        let store = self.bucket.platform().await?.store;
        let cover = Uuid::now_v7();
        let path = cover_path(cover);
        store
            .put(&path, data.into())
            .await
            .map_err(error::backend)?;
        let set = self
            .db
            .process(SetTitleCover {
                id: title,
                cover: Some((cover, format)),
            })
            .await;
        let unused = match &set {
            Ok(true) => old.map(cover_path),
            Ok(false) | Err(_) => Some(path),
        };
        if let Some(unused) = unused
            && let Err(delete) = delete_object(store.as_ref(), &unused).await
        {
            tracing::warn!(error = %delete, "an unused cover stays in the bucket");
        }
        if set? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}

/// Make `data` the cover of `title`, replacing any. [`Error::TooLarge`] over
/// 2 MiB, [`Error::NotAnImage`] unless JPEG, PNG or WebP, `NotFound` for an
/// unknown title.
pub struct SetCover {
    pub guard: ManageGuard,
    pub title: TitleId,
    pub data: Bytes,
}

impl Processor<SetCover> for LibraryService {
    type Output = TitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetCover", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetCover) -> Result<TitleEntity, Error> {
        self.store_cover(input.title, input.data).await?;
        self.title(input.title).await
    }
}

/// Delete the cover of `title`, if it has one; `NotFound` for an unknown
/// title.
pub struct RemoveCover {
    pub guard: ManageGuard,
    pub title: TitleId,
}

impl Processor<RemoveCover> for LibraryService {
    type Output = TitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:RemoveCover", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RemoveCover) -> Result<TitleEntity, Error> {
        let title = self.title(input.title).await?;
        let Some(cover) = title.cover_id else {
            return Ok(title);
        };
        let store = self.bucket.platform().await?.store;
        delete_object(store.as_ref(), &cover_path(cover)).await?;
        self.db
            .process(SetTitleCover {
                id: input.title,
                cover: None,
            })
            .await?;
        Ok(TitleEntity {
            cover_id: None,
            cover_type: None,
            ..title
        })
    }
}

/// A cover image.
#[derive(Debug, Clone)]
pub struct Cover {
    /// Its MIME type.
    pub content_type: &'static str,
    pub data: Bytes,
}

/// Cover `cover`; `NotFound` when no title has it any more.
pub struct GetCover {
    pub guard: BaseGuard,
    pub cover: Uuid,
}

impl Processor<GetCover> for LibraryService {
    type Output = Cover;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetCover", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetCover) -> Result<Cover, Error> {
        let format = self
            .db
            .process(FindTitleByCover { cover: input.cover })
            .await?
            .and_then(|title| title.cover_type)
            .ok_or(base::Error::NotFound)?;
        let store = self.bucket.platform().await?.store;
        Ok(Cover {
            content_type: format.as_str(),
            data: read_object(store.as_ref(), &cover_path(input.cover)).await?,
        })
    }
}
