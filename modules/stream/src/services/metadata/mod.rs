//! `MetadataService`: what AniDB and TMDB know about the library's titles.
//!
//! A title is linked to one entry of one provider, by hand or by the
//! matching job ([`automation`]) when a name leaves no doubt. The entry
//! fills in the original name, the synopsis, the year, the cover and the
//! names of unnamed episodes; its category and tags are only suggested.

mod anidb;
pub mod automation;
pub mod settings;
mod tmdb;

pub use anidb::RefreshAnidbTitles;

use crate::entities::db::episode::NameEpisodes;
use crate::entities::db::metadata_api::{
    FindMetadataApi, MetadataApiEntity, TMDB_TOKEN_ASSOCIATED_DATA,
};
use crate::entities::db::title::{
    ListWaitingTitles, MatchEvent, MatchState, SetMatchState, SetTitleFacts, TitleEntity, TitleId,
};
use crate::entities::db::title_source::{
    DeleteTitleSource, FindTitleSource, Provider, ProviderEpisode, TitleSourceEntity,
    UpsertTitleSource,
};
use crate::error::Error;
use crate::services::cover::MAX_COVER_BYTES;
use crate::services::library::{
    LibraryService, MAX_EPISODE_NAME_CHARS, MAX_EPISODE_NUMBER, MAX_LABEL_CHARS,
    MAX_SYNOPSIS_CHARS, MAX_TAGS, MAX_TITLE_CHARS, YEARS,
};
use crate::services::{ManageGuard, now_utc};
use crate::utils::metadata::clip;
use anyhow::anyhow;
use base::entities::redis::RedisDb;
use bytes::{Bytes, BytesMut};
use kanau::processor::Processor;
use reqwest::{RequestBuilder, StatusCode};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;
use type_safe_data::encryption::Key256;
use url::Url;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The longest search, in characters.
const MAX_QUERY_CHARS: usize = 100;
/// The most candidates a search returns.
const MAX_CANDIDATES: usize = 20;
/// The most aliases kept of an entry.
const MAX_ALIASES: usize = 20;
/// The largest answer of a provider's API.
const MAX_ANSWER_BYTES: usize = 8 * 1024 * 1024;

/// Where the providers are, each without a trailing `/`.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub anidb_api: String,
    /// The gzip file listing every anime's titles.
    pub anidb_titles: String,
    pub anidb_images: String,
    pub tmdb_api: String,
    /// Poster images of one size.
    pub tmdb_images: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            anidb_api: "http://api.anidb.net:9001/httpapi".to_owned(),
            anidb_titles: "https://anidb.net/api/anime-titles.xml.gz".to_owned(),
            anidb_images: "https://cdn.anidb.net/images/main".to_owned(),
            tmdb_api: "https://api.themoviedb.org/3".to_owned(),
            tmdb_images: "https://image.tmdb.org/t/p/w780".to_owned(),
        }
    }
}

/// The client the providers are asked with.
pub fn http_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent(concat!("Veritas-Stream/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Searches the providers and links titles to their entries.
#[derive(Clone)]
pub struct MetadataService {
    db: Db<PgSource, ReadWrite>,
    redis: RedisDb<ReadWrite>,
    secret_key: Option<Arc<Key256>>,
    http: reqwest::Client,
    endpoints: Arc<Endpoints>,
    library: LibraryService,
}

/// What a search at a provider found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub provider: Provider,
    /// Names the entry; see [`Reference`].
    pub reference: String,
    pub name: String,
    pub original_name: String,
    pub year: Option<i32>,
    /// `anime`, `tv` or `movie`.
    pub kind: &'static str,
}

/// A provider's entry, within the bounds of the tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderMetadata {
    pub provider: Provider,
    pub reference: String,
    pub name: String,
    pub original_name: String,
    pub synopsis: String,
    pub year: Option<i32>,
    pub aliases: Vec<String>,
    pub suggested_category: String,
    pub suggested_tags: Vec<String>,
    pub episodes: Vec<ProviderEpisode>,
    pub cover_url: Option<Url>,
}

impl ProviderMetadata {
    /// The entry cut to what a title, an episode and a tag may be.
    fn bounded(self) -> Self {
        let mut aliases: Vec<String> = Vec::new();
        for alias in self.aliases {
            let alias = clip(alias.trim(), MAX_TITLE_CHARS);
            if !alias.is_empty() && !aliases.iter().any(|kept| kept == alias) {
                aliases.push(alias.to_owned());
            }
        }
        aliases.truncate(MAX_ALIASES);
        let mut suggested_tags: Vec<String> = Vec::new();
        for tag in self.suggested_tags {
            let tag = tag.replace(',', " ");
            let tag = clip(tag.trim(), MAX_LABEL_CHARS);
            if !tag.is_empty() && !suggested_tags.iter().any(|kept| kept == tag) {
                suggested_tags.push(tag.to_owned());
            }
        }
        suggested_tags.truncate(MAX_TAGS);
        Self {
            provider: self.provider,
            reference: self.reference,
            name: clip(self.name.trim(), MAX_TITLE_CHARS).to_owned(),
            original_name: clip(self.original_name.trim(), MAX_TITLE_CHARS).to_owned(),
            synopsis: clip(self.synopsis.trim(), MAX_SYNOPSIS_CHARS).to_owned(),
            year: self.year.filter(|year| YEARS.contains(year)),
            aliases,
            suggested_category: clip(self.suggested_category.trim(), MAX_LABEL_CHARS).to_owned(),
            suggested_tags,
            episodes: self
                .episodes
                .into_iter()
                .map(|episode| ProviderEpisode {
                    number: episode.number,
                    name: clip(episode.name.trim(), MAX_EPISODE_NAME_CHARS).to_owned(),
                })
                .filter(|episode| episode.number <= MAX_EPISODE_NUMBER && !episode.name.is_empty())
                .collect(),
            cover_url: self.cover_url,
        }
    }
}

/// How a title stands with the providers.
#[derive(Debug, Clone)]
pub struct TitleMatch {
    pub state: MatchState,
    /// Set exactly when it is linked.
    pub source: Option<TitleSourceEntity>,
}

/// An entry of a provider. Its text form is what is stored and what a
/// candidate carries: AniDB `<anime id>`, TMDB `movie/<id>` or
/// `tv/<id>/<season>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reference {
    Anime(u32),
    Movie(u32),
    Season { show: u32, season: u32 },
}

impl Reference {
    /// The entry `text` names at `provider`; a TMDB show without a season
    /// means its first. `InvalidInput` for anything else.
    fn parse(provider: Provider, text: &str) -> Result<Self, Error> {
        let parts: Vec<&str> = text.trim().split('/').collect();
        let reference = match (provider, parts.as_slice()) {
            (Provider::Anidb, [aid]) => number(aid, 9).map(Self::Anime),
            (Provider::Tmdb, ["movie", id]) => number(id, 9).map(Self::Movie),
            (Provider::Tmdb, ["tv", id]) => {
                number(id, 9).map(|show| Self::Season { show, season: 1 })
            }
            (Provider::Tmdb, ["tv", id, season]) => number(id, 9)
                .zip(number(season, 3))
                .map(|(show, season)| Self::Season { show, season }),
            _ => None,
        };
        Ok(reference.ok_or(base::Error::InvalidInput)?)
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Anime(aid) => write!(f, "{aid}"),
            Self::Movie(id) => write!(f, "movie/{id}"),
            Self::Season { show, season } => write!(f, "tv/{show}/{season}"),
        }
    }
}

/// `text` as a number, when it is 1 to `limit` digits.
fn number(text: &str, limit: usize) -> Option<u32> {
    ((1..=limit).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// The year a date such as `1999-01-03` starts with.
fn year_of(date: &str) -> Option<i32> {
    date.trim().get(..4)?.parse().ok()
}

/// Whether `name` can be appended to an image server's address: a plain
/// file name.
fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// A provider's failure with its causes, without the URL.
fn provider_error(error: reqwest::Error) -> Error {
    let error = error.without_url();
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    Error::Provider(text)
}

impl MetadataService {
    /// `secret_key` is `MAILER_SECRET_KEY`, which seals TMDB's token;
    /// `http` is [`http_client`].
    pub fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        secret_key: Option<Arc<Key256>>,
        http: reqwest::Client,
        endpoints: Endpoints,
        library: LibraryService,
    ) -> Self {
        Self {
            db,
            redis,
            secret_key,
            http,
            endpoints: Arc::new(endpoints),
            library,
        }
    }

    fn key(&self) -> Result<&Key256, Error> {
        Ok(self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed for the TMDB token"
            ))
        })?)
    }

    /// The settings; [`Error::MetadataNotConfigured`] when none are saved.
    async fn api(&self) -> Result<MetadataApiEntity, Error> {
        self.db
            .process(FindMetadataApi)
            .await?
            .ok_or(Error::MetadataNotConfigured)
    }

    /// The TMDB access of `api`; [`Error::MetadataNotConfigured`] without a
    /// token.
    fn tmdb<'a>(&'a self, api: &'a MetadataApiEntity) -> Result<tmdb::Tmdb<'a>, Error> {
        let token = api
            .tmdb_token_encrypted
            .as_ref()
            .ok_or(Error::MetadataNotConfigured)?
            .decrypt(self.key()?, TMDB_TOKEN_ASSOCIATED_DATA)
            .map_err(|error| {
                base::Error::BusinessPanic(anyhow!("the TMDB token does not decrypt: {error}"))
            })?;
        Ok(tmdb::Tmdb {
            service: self,
            token,
            language: &api.language,
        })
    }

    /// The body `request` is answered with. `NotFound` for a 404;
    /// [`Error::Provider`] for any other failure and a body over `max`
    /// bytes.
    async fn get_capped(&self, request: RequestBuilder, max: usize) -> Result<Bytes, Error> {
        let response = request.send().await.map_err(provider_error)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(base::Error::NotFound.into());
        }
        let mut response = response.error_for_status().map_err(provider_error)?;
        let mut body = BytesMut::new();
        while let Some(chunk) = response.chunk().await.map_err(provider_error)? {
            if body.len().saturating_add(chunk.len()) > max {
                return Err(Error::Provider(format!("the answer is over {max} bytes")));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body.freeze())
    }

    /// What the entries of `provider` named like `query` are.
    async fn search(&self, provider: Provider, query: &str) -> Result<Vec<Candidate>, Error> {
        let query = query.trim();
        if !(1..=MAX_QUERY_CHARS).contains(&query.chars().count()) {
            return Err(base::Error::InvalidInput.into());
        }
        let api = self.api().await?;
        match provider {
            Provider::Anidb => self.search_anidb(&api, query).await,
            Provider::Tmdb => self.tmdb(&api)?.search(query).await,
        }
    }

    /// The entry `reference` names.
    async fn fetch(
        &self,
        api: &MetadataApiEntity,
        reference: Reference,
    ) -> Result<ProviderMetadata, Error> {
        match reference {
            Reference::Anime(aid) => self.anime(api, aid).await,
            Reference::Movie(id) => self.tmdb(api)?.movie(id).await,
            Reference::Season { show, season } => {
                let tmdb = self.tmdb(api)?;
                let show = tmdb.show(show).await?;
                tmdb.season(show, season).await
            }
        }
    }

    /// Link `title` to the entry `metadata`, which `event` found: fill in
    /// what the provider knows, name the unnamed episodes and take the
    /// cover. The name, the category and the tags stay. Nothing happens
    /// when `event` cannot happen to the title any more; a cover that
    /// cannot be fetched or stored is left out.
    async fn apply(
        &self,
        title: TitleId,
        event: MatchEvent,
        metadata: ProviderMetadata,
    ) -> Result<(), Error> {
        let current = self.library.title(title).await?;
        let Some(next) = current.match_state.after(event) else {
            return Ok(());
        };
        let known = |given: String, old: String| if given.is_empty() { old } else { given };
        self.db
            .process(SetTitleFacts {
                id: title,
                original_name: known(metadata.original_name, current.original_name),
                synopsis: known(metadata.synopsis, current.synopsis),
                year: metadata.year.or(current.year),
            })
            .await?;
        let (numbers, names) = metadata
            .episodes
            .iter()
            .filter_map(|episode| Some((i32::try_from(episode.number).ok()?, episode.name.clone())))
            .unzip();
        self.db
            .process(UpsertTitleSource {
                title,
                provider: metadata.provider,
                reference: metadata.reference,
                aliases: metadata.aliases,
                suggested_category: metadata.suggested_category,
                suggested_tags: metadata.suggested_tags,
                episode_names: metadata.episodes,
                at: now_utc(),
            })
            .await?;
        self.db
            .process(NameEpisodes {
                title,
                numbers,
                names,
            })
            .await?;
        if let Some(url) = metadata.cover_url {
            let stored = match self.get_capped(self.http.get(url), MAX_COVER_BYTES).await {
                Ok(data) => self.library.store_cover(title, data).await,
                Err(error) => Err(error),
            };
            if let Err(error) = stored {
                tracing::warn!(title = %title.0, error = %error, "a title's cover was not taken");
            }
        }
        self.db
            .process(SetMatchState {
                id: title,
                from: current.match_state,
                to: next,
            })
            .await?;
        Ok(())
    }

    /// How `title` stands with the providers; `NotFound` without it.
    async fn title_match(&self, title: TitleId) -> Result<TitleMatch, Error> {
        let state = self.library.title(title).await?.match_state;
        let source = self.db.process(FindTitleSource { title }).await?;
        Ok(TitleMatch { state, source })
    }
}

/// The entries of `provider` with a name like `query`, at most 20.
/// `InvalidInput` for a query that is empty or over 100 characters,
/// [`Error::MetadataNotConfigured`] when the provider is off or, for AniDB,
/// its title list was never loaded, [`Error::Provider`] when it fails.
pub struct SearchMetadata {
    pub guard: ManageGuard,
    pub provider: Provider,
    pub query: String,
}

impl Processor<SearchMetadata> for MetadataService {
    type Output = Vec<Candidate>;
    type Error = Error;

    #[tracing::instrument(name = "Service:SearchMetadata", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SearchMetadata) -> Result<Vec<Candidate>, Error> {
        self.search(input.provider, &input.query).await
    }
}

/// The entry `reference` of `provider`: AniDB `<anime id>`, TMDB
/// `movie/<id>`, `tv/<id>` (its first season) or `tv/<id>/<season>`.
/// `InvalidInput` for a malformed reference, `NotFound` for an unknown one,
/// [`Error::MetadataNotConfigured`] when the provider is off,
/// [`Error::Provider`] when it fails.
pub struct FetchMetadata {
    pub guard: ManageGuard,
    pub provider: Provider,
    pub reference: String,
}

impl Processor<FetchMetadata> for MetadataService {
    type Output = ProviderMetadata;
    type Error = Error;

    #[tracing::instrument(name = "Service:FetchMetadata", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: FetchMetadata) -> Result<ProviderMetadata, Error> {
        let reference = Reference::parse(input.provider, &input.reference)?;
        self.fetch(&self.api().await?, reference).await
    }
}

/// Link `title` to a provider's entry, replacing any link: as
/// [`FetchMetadata`], and `NotFound` for an unknown title. The entry fills
/// in the original name, the synopsis, the year, the cover and the names of
/// unnamed episodes.
pub struct LinkTitle {
    pub guard: ManageGuard,
    pub title: TitleId,
    pub provider: Provider,
    pub reference: String,
}

impl Processor<LinkTitle> for MetadataService {
    type Output = TitleMatch;
    type Error = Error;

    #[tracing::instrument(name = "Service:LinkTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: LinkTitle) -> Result<TitleMatch, Error> {
        let reference = Reference::parse(input.provider, &input.reference)?;
        self.library.title(input.title).await?;
        let metadata = self.fetch(&self.api().await?, reference).await?;
        self.apply(input.title, MatchEvent::Link, metadata).await?;
        self.title_match(input.title).await
    }
}

/// Remove the link of `title`, or say that no provider has it: the matching
/// job leaves it alone from now on. What the provider filled in stays.
/// `NotFound` for an unknown title.
pub struct UnlinkTitle {
    pub guard: ManageGuard,
    pub title: TitleId,
}

impl Processor<UnlinkTitle> for MetadataService {
    type Output = TitleMatch;
    type Error = Error;

    #[tracing::instrument(name = "Service:UnlinkTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UnlinkTitle) -> Result<TitleMatch, Error> {
        let state = self.library.title(input.title).await?.match_state;
        self.db
            .process(DeleteTitleSource { title: input.title })
            .await?;
        self.advance(input.title, state, MatchEvent::Unlink).await?;
        self.title_match(input.title).await
    }
}

/// Let the matching job look for `title` again, when it has no link.
/// `NotFound` for an unknown title.
pub struct RequeueTitle {
    pub guard: ManageGuard,
    pub title: TitleId,
}

impl Processor<RequeueTitle> for MetadataService {
    type Output = TitleMatch;
    type Error = Error;

    #[tracing::instrument(name = "Service:RequeueTitle", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RequeueTitle) -> Result<TitleMatch, Error> {
        let state = self.library.title(input.title).await?.match_state;
        self.advance(input.title, state, MatchEvent::Requeue)
            .await?;
        self.title_match(input.title).await
    }
}

impl MetadataService {
    /// Move `title` from `state` to where `event` leads, if anywhere.
    async fn advance(
        &self,
        title: TitleId,
        state: MatchState,
        event: MatchEvent,
    ) -> Result<(), Error> {
        if let Some(to) = state.after(event) {
            self.db
                .process(SetMatchState {
                    id: title,
                    from: state,
                    to,
                })
                .await?;
        }
        Ok(())
    }
}

/// How `title` stands with the providers; `NotFound` without it.
pub struct GetTitleMatch {
    pub guard: ManageGuard,
    pub title: TitleId,
}

impl Processor<GetTitleMatch> for MetadataService {
    type Output = TitleMatch;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetTitleMatch", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetTitleMatch) -> Result<TitleMatch, Error> {
        self.title_match(input.title).await
    }
}

/// The titles waiting for a match, pending or unmatched, the oldest first.
pub struct ListWaiting {
    pub guard: ManageGuard,
}

impl Processor<ListWaiting> for MetadataService {
    type Output = Vec<TitleEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListWaiting", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListWaiting) -> Result<Vec<TitleEntity>, Error> {
        Ok(self.db.process(ListWaitingTitles).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_is_stored_with_its_season() {
        let stored = |provider, text: &str| {
            Reference::parse(provider, text)
                .ok()
                .map(|reference| reference.to_string())
        };
        for (provider, given, expected) in [
            (Provider::Anidb, "17617", "17617"),
            (Provider::Tmdb, "movie/603", "movie/603"),
            (Provider::Tmdb, "tv/209867", "tv/209867/1"),
            (Provider::Tmdb, "tv/209867/0", "tv/209867/0"),
        ] {
            assert_eq!(stored(provider, given).as_deref(), Some(expected));
        }
        for (provider, given) in [
            (Provider::Anidb, ""),
            (Provider::Anidb, "1234567890"),
            (Provider::Anidb, "-1"),
            (Provider::Anidb, "movie/1"),
            (Provider::Tmdb, "603"),
            (Provider::Tmdb, "movie/"),
            (Provider::Tmdb, "movie/1/2"),
            (Provider::Tmdb, "tv/1/1000"),
            (Provider::Tmdb, "tv/../1"),
        ] {
            assert_eq!(stored(provider, given), None, "{given:?}");
        }
    }

    #[test]
    fn an_entry_is_cut_to_what_the_tables_take() {
        let entry = ProviderMetadata {
            provider: Provider::Tmdb,
            reference: "movie/1".to_owned(),
            name: "字".repeat(201),
            original_name: "字".repeat(201),
            synopsis: "字".repeat(5001),
            year: Some(1),
            aliases: vec!["a".to_owned(), " a ".to_owned(), String::new()],
            suggested_category: "字".repeat(41),
            suggested_tags: vec!["a,b".to_owned(), "a b".to_owned(), "字".repeat(41)],
            episodes: vec![
                ProviderEpisode {
                    number: 1,
                    name: "字".repeat(201),
                },
                ProviderEpisode {
                    number: 2,
                    name: " ".to_owned(),
                },
                ProviderEpisode {
                    number: 10_000,
                    name: "x".to_owned(),
                },
            ],
            cover_url: None,
        }
        .bounded();
        assert_eq!(entry.name.chars().count(), 200);
        assert_eq!(entry.original_name.chars().count(), 200);
        assert_eq!(entry.synopsis.chars().count(), 5000);
        assert_eq!(entry.year, None);
        assert_eq!(entry.aliases, ["a"]);
        assert_eq!(entry.suggested_category.chars().count(), 40);
        assert_eq!(entry.suggested_tags, ["a b".to_owned(), "字".repeat(40)]);
        assert_eq!(
            entry.episodes,
            [ProviderEpisode {
                number: 1,
                name: "字".repeat(200),
            }]
        );
    }
}
