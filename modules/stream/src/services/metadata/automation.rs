//! Matching titles on its own, where a name leaves no doubt.

use super::{MAX_QUERY_CHARS, MetadataService, Reference, anidb};
use crate::entities::db::anidb_title::FindAnidbExact;
use crate::entities::db::metadata_api::{FindMetadataApi, MetadataApiEntity};
use crate::entities::db::title::{ListPendingTitles, MatchEvent, TitleEntity};
use crate::entities::db::title_source::Provider;
use crate::error::Error;
use crate::utils::metadata::{clip, normalize, pick_exact};
use kanau::processor::Processor;

/// Look for the `limit` titles waiting the longest: link each to the entry
/// that alone has its name, or mark it unmatched. AniDB is asked first,
/// then TMDB, whose series are linked only when they have one season. How
/// many were linked; nothing happens while no provider is set up. Not
/// guarded: for the cron job.
pub struct MatchPending {
    pub limit: i64,
}

impl Processor<MatchPending> for MetadataService {
    type Output = u32;
    type Error = Error;

    #[tracing::instrument(name = "Service:MatchPending", skip_all, err)]
    async fn process(&self, input: MatchPending) -> Result<u32, Error> {
        let Some(api) = self.db.process(FindMetadataApi).await? else {
            return Ok(0);
        };
        if !anidb::has_titles(&api) && !self.has_tmdb(&api) {
            return Ok(0);
        }
        let pending = self
            .db
            .process(ListPendingTitles { limit: input.limit })
            .await?;
        let mut matched: u32 = 0;
        for title in pending {
            let found = match self.find_and_apply(&api, &title).await {
                Ok(found) => found,
                Err(error) => {
                    tracing::warn!(title = %title.id.0, error = %error, "matching a title failed");
                    false
                }
            };
            if found {
                matched = matched.saturating_add(1);
            } else {
                self.advance(title.id, title.match_state, MatchEvent::Missed)
                    .await?;
            }
        }
        Ok(matched)
    }
}

impl MetadataService {
    /// Whether TMDB can be asked.
    const fn has_tmdb(&self, api: &MetadataApiEntity) -> bool {
        api.tmdb_token_encrypted.is_some() && self.secret_key.is_some()
    }

    /// Link `title` to the only entry of its name, if there is one.
    async fn find_and_apply(
        &self,
        api: &MetadataApiEntity,
        title: &TitleEntity,
    ) -> Result<bool, Error> {
        let normalized = normalize(&title.name);
        if normalized.is_empty() {
            return Ok(false);
        }
        if anidb::has_titles(api) {
            let anime = self.db.process(FindAnidbExact { normalized }).await?;
            match anime.as_slice() {
                [] => {}
                [aid] => {
                    let aid = u32::try_from(*aid).map_err(|_| base::Error::NotFound)?;
                    let metadata = self.fetch(api, Reference::Anime(aid)).await?;
                    self.apply(title.id, MatchEvent::Found, metadata).await?;
                    return Ok(true);
                }
                _ => return Ok(false),
            }
        }
        if !self.has_tmdb(api) {
            return Ok(false);
        }
        let tmdb = self.tmdb(api)?;
        let candidates: Vec<_> = tmdb
            .search(clip(&title.name, MAX_QUERY_CHARS))
            .await?
            .into_iter()
            .map(|found| (found.reference, vec![found.name, found.original_name]))
            .collect();
        let Some(reference) = pick_exact(&title.name, &candidates) else {
            return Ok(false);
        };
        let metadata = match Reference::parse(Provider::Tmdb, reference)? {
            Reference::Season { show, season } => {
                let show = tmdb.show(show).await?;
                if show.number_of_seasons != 1 {
                    return Ok(false);
                }
                tmdb.season(show, season).await?
            }
            Reference::Movie(id) => tmdb.movie(id).await?,
            Reference::Anime(_) => return Ok(false),
        };
        self.apply(title.id, MatchEvent::Found, metadata).await?;
        Ok(true)
    }
}
