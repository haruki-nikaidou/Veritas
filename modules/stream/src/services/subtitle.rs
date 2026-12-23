//! Subtitles of episodes, more operations of
//! [`LibraryService`](super::library::LibraryService). A subtitle is stored
//! as WebVTT in the platform bucket and served through the web app.

use crate::entities::db::episode::EpisodeId;
use crate::entities::db::subtitle::{
    DeleteSubtitle as DeleteSubtitleRow, FindSubtitle, InsertSubtitle, SubtitleEntity,
};
use crate::error::{self, Error};
use crate::model::MAX_SUBTITLE_BYTES;
use crate::services::bucket::{delete_object, subtitle_path};
use crate::services::granted::redeem_file;
use crate::services::library::LibraryService;
use crate::services::{ManageGuard, member_of};
use crate::utils::subtitle::to_webvtt;
use bytes::Bytes;
use kanau::processor::Processor;
use object_store::ObjectStoreExt;
use service_storage::services::grant::Grant;
use service_storage::services::transfer::{OpenLocated, READ_PART_BYTES};
use uuid::Uuid;

/// The largest subtitle file, as [`ObjectReader`](service_storage::services::transfer::ObjectReader)
/// counts: it fits in one part.
const MAX_GRANTED_BYTES: u64 = MAX_SUBTITLE_BYTES as u64;
const _: () = assert!(MAX_GRANTED_BYTES <= READ_PART_BYTES);

/// The longest label, in characters.
const MAX_LABEL_CHARS: usize = 100;
/// The longest language tag, in bytes.
const MAX_LANGUAGE_BYTES: usize = 35;

/// Whether `tag` is a language tag as the table accepts it: 2 or 3 letters,
/// then any `-` subtags of 2 to 8 letters and digits, at most 35 bytes.
pub fn is_language_tag(tag: &str) -> bool {
    if tag.len() > MAX_LANGUAGE_BYTES {
        return false;
    }
    let mut parts = tag.split('-');
    let primary = parts.next().unwrap_or_default();
    (2..=3).contains(&primary.len())
        && primary.bytes().all(|byte| byte.is_ascii_alphabetic())
        && parts.all(|part| {
            (2..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

/// Add a subtitle file to `episode`: a `.vtt` file, or a `.ass` file
/// converted to WebVTT. [`Error::TooLarge`] over 2 MiB, `InvalidInput` for
/// a malformed language or a label that is empty or over 100 characters,
/// [`Error::Subtitle`] for a file that cannot be used, `NotFound` for an
/// unknown episode.
pub struct AddSubtitle {
    pub guard: ManageGuard,
    pub episode: EpisodeId,
    pub language: String,
    pub label: String,
    pub filename: String,
    pub data: Bytes,
}

impl Processor<AddSubtitle> for LibraryService {
    type Output = SubtitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:AddSubtitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: AddSubtitle) -> Result<SubtitleEntity, Error> {
        if input.data.len() > MAX_SUBTITLE_BYTES {
            return Err(Error::TooLarge);
        }
        let language = input.language.trim().to_owned();
        let label = input.label.trim().to_owned();
        let label_chars = label.chars().count();
        if !is_language_tag(&language) || label_chars == 0 || label_chars > MAX_LABEL_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let vtt = to_webvtt(&input.filename, &input.data).map_err(Error::Subtitle)?;
        let size_bytes = i64::try_from(vtt.len()).map_err(|_| Error::TooLarge)?;
        let store = self.bucket.platform().await?.store;
        let id = Uuid::now_v7();
        let path = subtitle_path(id);
        store
            .put(&path, Bytes::from(vtt).into())
            .await
            .map_err(error::backend)?;
        let inserted = self
            .db
            .process(InsertSubtitle {
                id,
                episode: input.episode,
                language,
                label,
                size_bytes,
            })
            .await;
        match inserted {
            Ok(subtitle) => Ok(subtitle),
            Err(error) => {
                if let Err(delete) = delete_object(store.as_ref(), &path).await {
                    tracing::warn!(error = %delete, "an unused subtitle file stays in the bucket");
                }
                Err(match &error {
                    sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                        base::Error::NotFound.into()
                    }
                    _ => error.into(),
                })
            }
        }
    }
}

/// Add the subtitle file `grant` names (a token, or a FileVFD an agent's
/// script handed) to `episode`, as [`AddSubtitle`] does; it is stored when
/// this answers, and the granted file is not needed any more.
///
/// Fails as [`AddSubtitle`] does, and for a grant that is invalid
/// ([`GrantInvalid`](service_storage::error::Error::GrantInvalid)), of a
/// directory or of another member (`PermissionsDenied`), or of a file that
/// is not stored (`NotFound`).
pub struct AddGrantedSubtitle {
    pub guard: ManageGuard,
    pub episode: EpisodeId,
    pub language: String,
    pub label: String,
    pub grant: Grant,
}

impl Processor<AddGrantedSubtitle> for LibraryService {
    type Output = SubtitleEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:AddGrantedSubtitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: AddGrantedSubtitle) -> Result<SubtitleEntity, Error> {
        let member = member_of(&input.guard)?;
        let location = redeem_file(&self.grants, input.grant, member)
            .await?
            .location;
        let filename = location.base.clone();
        let mut file = self.transfers.process(OpenLocated { location }).await?;
        if file.size_bytes() > MAX_GRANTED_BYTES {
            return Err(Error::TooLarge);
        }
        let data = file.next().await?.unwrap_or_default();
        self.process(AddSubtitle {
            guard: input.guard,
            episode: input.episode,
            language: input.language,
            label: input.label,
            filename,
            data,
        })
        .await
    }
}

/// Delete subtitle `id`; `NotFound` without it.
pub struct DeleteSubtitle {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<DeleteSubtitle> for LibraryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteSubtitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteSubtitle) -> Result<(), Error> {
        self.db
            .process(FindSubtitle { id: input.id })
            .await?
            .ok_or(base::Error::NotFound)?;
        let store = self.bucket.platform().await?.store;
        delete_object(store.as_ref(), &subtitle_path(input.id)).await?;
        if !self.db.process(DeleteSubtitleRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_tags_follow_the_tables_pattern() {
        for tag in ["ja", "jpn", "en-US", "zh-Hant-TW", "de-1996"] {
            assert!(is_language_tag(tag), "{tag:?}");
        }
        for tag in [
            "",
            "j",
            "japa",
            "en-",
            "en-U",
            "en_US",
            "en-toolongtag",
            "1a",
        ] {
            assert!(!is_language_tag(tag), "{tag:?}");
        }
        assert!(!is_language_tag(&format!("en{}", "-abcdefgh".repeat(4))));
    }
}
