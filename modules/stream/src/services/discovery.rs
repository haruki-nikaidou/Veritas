//! `DiscoveryService`: what a member may want to watch, what they watched,
//! and searching the library.

use crate::entities::db::episode::EpisodeId;
use crate::entities::db::title::{
    ListJustAdded, ListTitlesByIds, SearchTitles as SearchTitleRows, TitleEntity, TitleId,
};
use crate::entities::db::watch::{ListContinueWatching, ListSimilarTitles, ListWatchHistory};
use crate::error::Error;
use crate::services::{BaseGuard, member_of};
use crate::utils::metadata::escape_like;
use kanau::processor::Processor;
use std::collections::HashMap;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// The most titles to go on with.
const MAX_CONTINUE: i64 = 12;
/// The most titles just added.
const MAX_JUST_ADDED: i64 = 18;
/// The most similar titles.
const MAX_SIMILAR: i64 = 18;
/// The most titles a search finds.
const MAX_FOUND: i64 = 60;
/// The longest search, in characters.
const MAX_QUERY_CHARS: usize = 100;

/// Finds titles for a member.
#[derive(Clone)]
pub struct DiscoveryService {
    db: Db<PgSource, ReadOnly>,
}

/// A title a member is watching, and where they go on.
#[derive(Debug, Clone)]
pub struct ContinueItem {
    pub title: TitleEntity,
    pub episode: EpisodeId,
    pub number: i32,
    pub name: String,
    /// 0 for an episode not started.
    pub position_ms: i64,
    pub duration_ms: i64,
    /// The thumbnail of the episode, if it has one.
    pub thumbnail: Option<Uuid>,
}

/// What the first page shows a member.
#[derive(Debug, Clone)]
pub struct Overview {
    /// The last watched first.
    pub continue_watching: Vec<ContinueItem>,
    /// Those that can be watched, the newest first.
    pub just_added: Vec<TitleEntity>,
    /// Not opened yet, the closest to what they watched first.
    pub similar: Vec<TitleEntity>,
}

/// A title a member watched.
#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub title: TitleEntity,
    /// The episode they watched last.
    pub episode: EpisodeId,
    pub number: i32,
    pub name: String,
    /// How many of its episodes they opened.
    pub episodes_watched: i64,
    /// UTC.
    pub watched_at: PrimitiveDateTime,
}

/// The titles of `ids` in their order, copied from `titles`.
fn in_order(ids: &[TitleId], titles: &HashMap<TitleId, TitleEntity>) -> Vec<TitleEntity> {
    ids.iter()
        .filter_map(|id| titles.get(id))
        .cloned()
        .collect()
}

impl DiscoveryService {
    pub const fn new(db: Db<PgSource, ReadOnly>) -> Self {
        Self { db }
    }

    /// The titles among `ids`, by ID.
    async fn titles(&self, ids: Vec<TitleId>) -> Result<HashMap<TitleId, TitleEntity>, Error> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let titles = self.db.process(ListTitlesByIds { ids }).await?;
        Ok(titles.into_iter().map(|title| (title.id, title)).collect())
    }
}

/// What the first page shows the caller. A service account watches nothing,
/// so it sees only what was just added.
pub struct Explore {
    pub guard: BaseGuard,
}

impl Processor<Explore> for DiscoveryService {
    type Output = Overview;
    type Error = Error;

    #[tracing::instrument(name = "Service:Explore", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: Explore) -> Result<Overview, Error> {
        let just_added = self
            .db
            .process(ListJustAdded {
                limit: MAX_JUST_ADDED,
            })
            .await?;
        let (continues, similar) = match member_of(&input.guard) {
            Ok(member) => (
                self.db
                    .process(ListContinueWatching {
                        member,
                        title: None,
                        limit: MAX_CONTINUE,
                    })
                    .await?,
                self.db
                    .process(ListSimilarTitles {
                        member,
                        limit: MAX_SIMILAR,
                    })
                    .await?,
            ),
            Err(_) => (Vec::new(), Vec::new()),
        };
        let ids = continues
            .iter()
            .map(|row| row.title_id)
            .chain(just_added.iter().copied())
            .chain(similar.iter().copied())
            .collect();
        let titles = self.titles(ids).await?;
        Ok(Overview {
            continue_watching: continues
                .into_iter()
                .filter_map(|row| {
                    Some(ContinueItem {
                        title: titles.get(&row.title_id)?.clone(),
                        episode: row.episode_id,
                        number: row.number,
                        name: row.name,
                        position_ms: row.position_ms,
                        duration_ms: row.duration_ms,
                        thumbnail: row.thumbnail_id,
                    })
                })
                .collect(),
            just_added: in_order(&just_added, &titles),
            similar: in_order(&similar, &titles),
        })
    }
}

/// Every title the caller watched, the last watched first; none for a
/// service account.
pub struct History {
    pub guard: BaseGuard,
}

impl Processor<History> for DiscoveryService {
    type Output = Vec<HistoryEntry>;
    type Error = Error;

    #[tracing::instrument(name = "Service:History", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: History) -> Result<Vec<HistoryEntry>, Error> {
        let Ok(member) = member_of(&input.guard) else {
            return Ok(Vec::new());
        };
        let rows = self.db.process(ListWatchHistory { member }).await?;
        let mut titles = self
            .titles(rows.iter().map(|row| row.title_id).collect())
            .await?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                Some(HistoryEntry {
                    title: titles.remove(&row.title_id)?,
                    episode: row.episode_id,
                    number: row.number,
                    name: row.name,
                    episodes_watched: row.episodes_watched,
                    watched_at: row.watched_at,
                })
            })
            .collect())
    }
}

/// The titles with `query` in their name, original name, category, a tag or
/// another name of theirs, at most 60: those whose name starts with it
/// first. None for an empty query; `InvalidInput` for one over 100
/// characters.
pub struct SearchTitles {
    pub guard: BaseGuard,
    pub query: String,
}

impl Processor<SearchTitles> for DiscoveryService {
    type Output = Vec<TitleEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SearchTitles", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SearchTitles) -> Result<Vec<TitleEntity>, Error> {
        let query = input.query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        let query = escape_like(query);
        let found = self
            .db
            .process(SearchTitleRows {
                pattern: format!("%{query}%"),
                prefix: format!("{query}%"),
                limit: MAX_FOUND,
            })
            .await?;
        let titles = self.titles(found.clone()).await?;
        Ok(in_order(&found, &titles))
    }
}
