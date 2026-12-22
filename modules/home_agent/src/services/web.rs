//! `WebService`: the web the agent reaches. Fetching reaches public
//! addresses only ([`crate::utils::net`]); searching asks the configured
//! backend, SearXNG or Brave.

use crate::entities::db::search_backend::{
    API_KEY_ASSOCIATED_DATA, ApiKey, DeleteSearchBackend as DeleteBackendRow, FindSearchBackend,
    SearchBackendEntity, SearchProvider, UpsertSearchBackend,
};
use crate::error::Error;
use crate::services::{ManageGuard, now_utc};
use crate::utils::net::check_public_url;
use agent_fs::MAX_FILE_BYTES;
use anyhow::anyhow;
use bytes::{Bytes, BytesMut};
use kanau::processor::Processor;
use reqwest::Method;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use serde::Deserialize;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use url::Url;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_HEADERS: usize = 20;
const MAX_REQUEST_BODY_BYTES: usize = 1024 * 1024;
const MAX_QUERY_CHARS: usize = 400;
const MAX_HITS: u32 = 10;
const MAX_API_KEY_BYTES: usize = 4096;
const BRAVE_URL: &str = "https://api.search.brave.com/res/v1/web/search";

/// What a fetch answered.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Bytes,
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// Fetches pages and searches the web.
#[derive(Clone)]
pub struct WebService {
    db: Db<PgSource, ReadWrite>,
    secret_key: Option<Arc<Key256>>,
    fetch: reqwest::Client,
    search: reqwest::Client,
}

impl WebService {
    /// `fetch` and `search` are [`crate::utils::net::fetch_client`] and
    /// [`crate::utils::net::search_client`]; `secret_key` encrypts and
    /// decrypts Brave's key.
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        secret_key: Option<Arc<Key256>>,
        fetch: reqwest::Client,
        search: reqwest::Client,
    ) -> Self {
        Self {
            db,
            secret_key,
            fetch,
            search,
        }
    }

    fn key(&self) -> Result<&Key256, Error> {
        self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed for the search backend's API key"
            ))
            .into()
        })
    }

    /// Fetch `url` with `method` (`GET` or `POST`), `headers` and `body`.
    /// Unguarded: for the script host. Errors are what the script is told.
    #[tracing::instrument(
        name = "HTTP:WebService.fetch",
        skip_all,
        fields(
            http.response.status_code = tracing::field::Empty,
            bytes = tracing::field::Empty,
        )
    )]
    pub async fn fetch(
        &self,
        url: &str,
        method: &str,
        headers: &[(String, String)],
        body: Option<Bytes>,
    ) -> Result<Fetched, String> {
        let url = Url::parse(url).map_err(|error| format!("the URL is invalid: {error}"))?;
        check_public_url(&url)?;
        let method = match method.to_ascii_uppercase().as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            _ => return Err("the method must be GET or POST".to_owned()),
        };
        if headers.len() > MAX_HEADERS {
            return Err("at most 20 headers".to_owned());
        }
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            let name = HeaderName::try_from(name.as_str())
                .map_err(|_| format!("invalid header name {name:?}"))?;
            if name == reqwest::header::HOST || name == reqwest::header::CONTENT_LENGTH {
                return Err(format!("the {name} header cannot be set"));
            }
            let value = HeaderValue::try_from(value.as_str())
                .map_err(|_| format!("invalid value for header {name}"))?;
            map.append(name, value);
        }
        let mut request = self.fetch.request(method, url).headers(map);
        if let Some(body) = body {
            if body.len() > MAX_REQUEST_BODY_BYTES {
                return Err("the request body is larger than 1 MiB".to_owned());
            }
            request = request.body(body);
        }
        let mut response = request
            .send()
            .await
            .map_err(|error| format!("the request failed: {}", error_chain(&error)))?;
        let status = response.status().as_u16();
        let span = tracing::Span::current();
        span.record("http.response.status_code", status);
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let mut body = BytesMut::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("reading the response failed: {}", error_chain(&error)))?
        {
            if body.len().saturating_add(chunk.len()) > MAX_FILE_BYTES {
                return Err("the response is larger than 8 MiB".to_owned());
            }
            body.extend_from_slice(&chunk);
        }
        span.record("bytes", body.len());
        Ok(Fetched {
            status,
            content_type,
            body: body.freeze(),
        })
    }

    /// Whether a search backend is set.
    pub async fn search_configured(&self) -> Result<bool, Error> {
        Ok(self.db.process(FindSearchBackend).await?.is_some())
    }

    /// Search the web for `query` (1 to 400 characters), at most `limit`
    /// (1 to 10) results. [`Error::NoSearch`] without a backend.
    #[tracing::instrument(name = "Service:WebService.search", skip_all)]
    pub async fn search(&self, query: &str, limit: u32) -> Result<Vec<SearchHit>, Error> {
        let query = query.trim();
        if !(1..=MAX_QUERY_CHARS).contains(&query.chars().count()) {
            return Err(base::Error::InvalidInput.into());
        }
        let limit = limit.clamp(1, MAX_HITS);
        let backend = self
            .db
            .process(FindSearchBackend)
            .await?
            .ok_or(Error::NoSearch)?;
        let hits = match backend.provider {
            SearchProvider::Searxng => self.searxng(&backend, query).await?,
            SearchProvider::Brave => self.brave(&backend, query, limit).await?,
        };
        Ok(hits
            .into_iter()
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .collect())
    }

    #[tracing::instrument(name = "HTTP:SearXNG.search", skip_all, err)]
    async fn searxng(
        &self,
        backend: &SearchBackendEntity,
        query: &str,
    ) -> Result<Vec<SearchHit>, Error> {
        #[derive(Deserialize)]
        struct Answer {
            #[serde(default)]
            results: Vec<Result_>,
        }
        #[derive(Deserialize)]
        struct Result_ {
            #[serde(default)]
            title: String,
            #[serde(default)]
            url: String,
            #[serde(default)]
            content: String,
        }
        let base_url = backend
            .base_url
            .as_deref()
            .ok_or_else(|| base::Error::Io(anyhow!("the SearXNG backend has no address")))?;
        let answer: Answer = self
            .search
            .get(format!("{}/search", base_url.trim_end_matches('/')))
            .query(&[("q", query), ("format", "json")])
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(search_failed)?
            .json()
            .await
            .map_err(search_failed)?;
        Ok(answer
            .results
            .into_iter()
            .map(|hit| SearchHit {
                title: hit.title,
                url: hit.url,
                snippet: hit.content,
            })
            .collect())
    }

    #[tracing::instrument(name = "HTTP:Brave.search", skip_all, err)]
    async fn brave(
        &self,
        backend: &SearchBackendEntity,
        query: &str,
        limit: u32,
    ) -> Result<Vec<SearchHit>, Error> {
        #[derive(Deserialize)]
        struct Answer {
            web: Option<Web>,
        }
        #[derive(Deserialize)]
        struct Web {
            #[serde(default)]
            results: Vec<Result_>,
        }
        #[derive(Deserialize)]
        struct Result_ {
            #[serde(default)]
            title: String,
            #[serde(default)]
            url: String,
            #[serde(default)]
            description: String,
        }
        let encrypted = backend
            .api_key_encrypted
            .as_ref()
            .ok_or_else(|| base::Error::Io(anyhow!("the Brave backend has no key")))?;
        let api_key = encrypted
            .decrypt(self.key()?, API_KEY_ASSOCIATED_DATA)
            .map_err(|error| {
                base::Error::BusinessPanic(anyhow!(
                    "the search backend's API key does not decrypt: {error}"
                ))
            })?;
        let answer: Answer = self
            .search
            .get(BRAVE_URL)
            .query(&[("q", query), ("count", &limit.to_string())])
            .header("Accept", "application/json")
            .header("X-Subscription-Token", api_key.as_str())
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(search_failed)?
            .json()
            .await
            .map_err(search_failed)?;
        Ok(answer
            .web
            .map(|web| web.results)
            .unwrap_or_default()
            .into_iter()
            .map(|hit| SearchHit {
                title: hit.title,
                url: hit.url,
                snippet: hit.description,
            })
            .collect())
    }
}

/// A search backend's failure, without the URL: the query is in it.
fn search_failed(error: reqwest::Error) -> Error {
    base::Error::Io(anyhow!(
        "the search backend failed: {}",
        error_chain(&error.without_url())
    ))
    .into()
}

/// `error` with its sources, so a refused redirect or address says why.
fn error_chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

/// The search backend, as administrators see it: without its key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchBackendView {
    /// `false`: no search, and the other fields are empty.
    pub configured: bool,
    pub provider: Option<SearchProvider>,
    pub base_url: String,
    pub has_api_key: bool,
}

impl From<Option<SearchBackendEntity>> for SearchBackendView {
    fn from(row: Option<SearchBackendEntity>) -> Self {
        row.map_or_else(Self::default, |row| Self {
            configured: true,
            provider: Some(row.provider),
            base_url: row.base_url.unwrap_or_default(),
            has_api_key: row.api_key_encrypted.is_some(),
        })
    }
}

/// The search backend.
pub struct GetSearchBackend {
    pub guard: ManageGuard,
}

impl Processor<GetSearchBackend> for WebService {
    type Output = SearchBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetSearchBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetSearchBackend) -> Result<SearchBackendView, Error> {
        Ok(self.db.process(FindSearchBackend).await?.into())
    }
}

/// Set the search backend. SearXNG takes an http(s) `base_url` and no key;
/// Brave takes no `base_url`, and a key of 1 to 4096 bytes or, with `None`,
/// keeps the Brave key stored. `InvalidInput` otherwise.
pub struct SetSearchBackend {
    pub guard: ManageGuard,
    pub provider: SearchProvider,
    pub base_url: Option<Url>,
    pub api_key: Option<String>,
}

impl Processor<SetSearchBackend> for WebService {
    type Output = SearchBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetSearchBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetSearchBackend) -> Result<SearchBackendView, Error> {
        let api_key = input
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty());
        let row = match input.provider {
            SearchProvider::Searxng => {
                let Some(url) = input
                    .base_url
                    .filter(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
                else {
                    return Err(base::Error::InvalidInput.into());
                };
                if api_key.is_some() {
                    return Err(base::Error::InvalidInput.into());
                }
                UpsertSearchBackend {
                    provider: SearchProvider::Searxng,
                    // `Url` keeps a trailing `/` on a bare host; a search
                    // appends its own path.
                    base_url: Some(url.as_str().trim_end_matches('/').to_owned()),
                    api_key: None,
                    keep_key: false,
                    at: now_utc(),
                }
            }
            SearchProvider::Brave => {
                if input.base_url.is_some() {
                    return Err(base::Error::InvalidInput.into());
                }
                let api_key = match api_key {
                    Some(key) if key.len() > MAX_API_KEY_BYTES => {
                        return Err(base::Error::InvalidInput.into());
                    }
                    Some(key) => Some(
                        ApiKey::encrypt(self.key()?, key, API_KEY_ASSOCIATED_DATA)
                            .map_err(|error| base::Error::Io(error.into()))?,
                    ),
                    None => {
                        let stored = self.db.process(FindSearchBackend).await?;
                        let keeps = stored.is_some_and(|row| {
                            row.provider == SearchProvider::Brave && row.api_key_encrypted.is_some()
                        });
                        if !keeps {
                            return Err(base::Error::InvalidInput.into());
                        }
                        None
                    }
                };
                UpsertSearchBackend {
                    provider: SearchProvider::Brave,
                    base_url: None,
                    keep_key: api_key.is_none(),
                    api_key,
                    at: now_utc(),
                }
            }
        };
        let row = self.db.process(row).await?;
        Ok(Some(row).into())
    }
}

/// Remove the search backend, turning search off.
pub struct DeleteSearchBackend {
    pub guard: ManageGuard,
}

impl Processor<DeleteSearchBackend> for WebService {
    type Output = SearchBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteSearchBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteSearchBackend) -> Result<SearchBackendView, Error> {
        self.db.process(DeleteBackendRow).await?;
        Ok(SearchBackendView::default())
    }
}
