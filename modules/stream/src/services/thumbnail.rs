//! Thumbnails of episodes, one more operation of
//! [`LibraryService`](super::library::LibraryService). The stream agent
//! takes a frame of each video it packages and stores it beside the HLS
//! files; it is named by its submission, so a new video has a new one.

use crate::entities::db::submission::FindSubmission;
use crate::error::Error;
use crate::model::THUMBNAIL_FILE;
use crate::services::BaseGuard;
use crate::services::bucket::{media_path, read_object};
use crate::services::library::LibraryService;
use bytes::Bytes;
use kanau::processor::Processor;
use uuid::Uuid;

/// Thumbnail `thumbnail`, a JPEG; `NotFound` when no video has it any more.
pub struct GetThumbnail {
    pub guard: BaseGuard,
    pub thumbnail: Uuid,
}

impl Processor<GetThumbnail> for LibraryService {
    type Output = Bytes;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetThumbnail", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetThumbnail) -> Result<Bytes, Error> {
        let submission = self
            .db
            .process(FindSubmission {
                id: input.thumbnail,
            })
            .await?
            .filter(|submission| submission.thumbnail)
            .ok_or(base::Error::NotFound)?;
        let store = self.bucket.platform().await?.store;
        read_object(store.as_ref(), &media_path(submission.id, THUMBNAIL_FILE)).await
    }
}
