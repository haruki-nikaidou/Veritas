//! `MemoryService`: what agents remember about each member, kept on a
//! Hindsight server (HTTP API v1). Each member has a bank of its own,
//! `<bank_prefix>-<member ID>`, which the first memory creates. Without a
//! backend row, memory is off: recalls find nothing and nothing is kept.

use crate::entities::db::memory_backend::{
    API_KEY_ASSOCIATED_DATA, FindMemoryBackend, MemoryBackendEntity,
};
use crate::error::Error;
use anyhow::anyhow;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tracing::Instrument;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// How long one request to Hindsight may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// The most tokens of memories a recall returns.
const RECALL_MAX_TOKENS: u32 = 1024;

/// Recalls and keeps memories.
#[derive(Clone)]
pub struct MemoryService {
    db: Db<PgSource, ReadOnly>,
    secret_key: Option<Arc<Key256>>,
    http: reqwest::Client,
}

impl MemoryService {
    /// `secret_key` decrypts the backend's key.
    pub fn new(db: Db<PgSource, ReadOnly>, secret_key: Option<Arc<Key256>>) -> Self {
        Self {
            db,
            secret_key,
            http: reqwest::Client::new(),
        }
    }

    /// A request to `path` of `backend`'s bank for `member`, authenticated
    /// when it has a key.
    fn request(
        &self,
        backend: &MemoryBackendEntity,
        member: MemberId,
        path: &str,
    ) -> Result<reqwest::RequestBuilder, Error> {
        let url = format!(
            "{}/v1/default/banks/{}/memories{path}",
            backend.base_url,
            bank_id(&backend.bank_prefix, member)
        );
        let request = self.http.post(url).timeout(REQUEST_TIMEOUT);
        let Some(encrypted) = &backend.api_key_encrypted else {
            return Ok(request);
        };
        let key = self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed to decrypt the memory backend's API key"
            ))
        })?;
        let api_key = encrypted
            .decrypt(key, API_KEY_ASSOCIATED_DATA)
            .map_err(|error| {
                base::Error::BusinessPanic(anyhow!(
                    "the memory backend's API key does not decrypt: {error}"
                ))
            })?;
        Ok(request.bearer_auth(api_key.as_str()))
    }
}

/// The bank of `member` under `prefix`.
pub fn bank_id(prefix: &str, member: MemberId) -> String {
    format!("{prefix}-{}", member.0)
}

/// A failure to reach Hindsight or an answer it should not give.
fn unavailable(error: impl std::fmt::Display) -> Error {
    base::Error::Io(anyhow!("Hindsight: {error}")).into()
}

#[derive(Serialize)]
struct RecallRequest<'a> {
    query: &'a str,
    budget: &'static str,
    max_tokens: u32,
}

#[derive(Deserialize)]
struct RecallResponse {
    results: Vec<RecalledMemory>,
}

#[derive(Deserialize)]
struct RecalledMemory {
    text: String,
}

/// The memories about `member` that bear on `query`, most relevant first.
/// Unguarded: for AI applications' services, on behalf of a member they
/// already checked.
pub struct Recall {
    pub member: MemberId,
    pub query: String,
}

impl Processor<Recall> for MemoryService {
    type Output = Vec<String>;
    type Error = Error;

    #[tracing::instrument(name = "Service:Recall", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Recall) -> Result<Vec<String>, Error> {
        let Some(backend) = self.db.process(FindMemoryBackend).await? else {
            return Ok(Vec::new());
        };
        let response = self
            .request(&backend, input.member, "/recall")?
            .json(&RecallRequest {
                query: &input.query,
                budget: "low",
                max_tokens: RECALL_MAX_TOKENS,
            })
            .send()
            .instrument(tracing::info_span!("HTTP:Hindsight.recall"))
            .await
            .map_err(unavailable)?;
        // A bank nothing was kept in yet does not exist.
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        let recalled: RecallResponse = response
            .error_for_status()
            .map_err(unavailable)?
            .json()
            .await
            .map_err(unavailable)?;
        Ok(recalled
            .results
            .into_iter()
            .map(|memory| memory.text)
            .collect())
    }
}

/// Whether a memory backend is configured.
pub struct Configured;

impl Processor<Configured> for MemoryService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:Configured", skip_all, err)]
    async fn process(&self, _: Configured) -> Result<bool, Error> {
        Ok(self.db.process(FindMemoryBackend).await?.is_some())
    }
}

#[derive(Serialize)]
struct RetainRequest<'a> {
    items: [RetainItem<'a>; 1],
    #[serde(rename = "async")]
    asynchronous: bool,
}

#[derive(Serialize)]
struct RetainItem<'a> {
    content: &'a str,
    context: &'a str,
    document_id: String,
}

/// Keep `content` about `member`, as document `document_id` (keeping it
/// again replaces it). Hindsight extracts the memories after answering.
/// Unguarded: for AI applications' services, on behalf of a member they
/// already checked.
pub struct Retain {
    pub member: MemberId,
    pub content: String,
    /// What the content is, e.g. the AI application's key.
    pub context: String,
    pub document_id: Uuid,
}

impl Processor<Retain> for MemoryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:Retain", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Retain) -> Result<(), Error> {
        let Some(backend) = self.db.process(FindMemoryBackend).await? else {
            return Ok(());
        };
        self.request(&backend, input.member, "")?
            .json(&RetainRequest {
                items: [RetainItem {
                    content: &input.content,
                    context: &input.context,
                    document_id: input.document_id.to_string(),
                }],
                asynchronous: true,
            })
            .send()
            .instrument(tracing::info_span!("HTTP:Hindsight.retain"))
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(unavailable)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_member_has_a_bank_under_the_prefix() {
        let member = MemberId(Uuid::from_u128(0x0123_4567_89ab_7def_8123_4567_89ab_cdef));
        assert_eq!(
            bank_id("veritas", member),
            "veritas-01234567-89ab-7def-8123-456789abcdef"
        );
    }
}
