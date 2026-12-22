//! `SettingsService`: how every AI application's agent behaves, and the
//! memory backend.

use crate::config::{AgentConfig, EmbeddingConfig};
use crate::entities::db::memory_backend::{
    API_KEY_ASSOCIATED_DATA, DeleteMemoryBackend as DeleteBackendRow, FindMemoryBackend,
    MemoryBackendEntity, UpsertMemoryBackend,
};
use crate::entities::db::provider::{ApiKey, FindProvider, ProviderId};
use crate::error::Error;
use crate::services::provider::{find_model, provider_config};
use crate::services::{ManageGuard, now_utc, provider_api_key};
use anyhow::anyhow;
use base::services::config::{ConfigLoader, ConfigUpdater, LoadConfig, UpdateConfig};
use kanau::processor::Processor;
use rig::providers::registry::ProviderConfig;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use url::Url;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_SYSTEM_PROMPT_CHARS: usize = 16_000;
const MAX_TURNS: std::ops::RangeInclusive<u32> = 1..=32;
const MAX_OUTPUT_TOKENS: std::ops::RangeInclusive<u32> = 256..=32_768;
const MAX_BANK_PREFIX_CHARS: usize = 32;
const MAX_API_KEY_BYTES: usize = 4096;
const MAX_EMBEDDING_MODEL_CHARS: usize = 256;
const EMBEDDING_DIMENSIONS: std::ops::RangeInclusive<u32> = 1..=8192;

/// Reads and changes the agent settings and the memory backend.
#[derive(Clone)]
pub struct SettingsService {
    db: Db<PgSource, ReadWrite>,
    config: ConfigLoader,
    updater: ConfigUpdater,
    secret_key: Option<Arc<Key256>>,
}

impl SettingsService {
    /// `secret_key` is `MAILER_SECRET_KEY`; `None` while it is unset, which
    /// refuses to store a memory backend's API key.
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        config: ConfigLoader,
        updater: ConfigUpdater,
        secret_key: Option<Arc<Key256>>,
    ) -> Self {
        Self {
            db,
            config,
            updater,
            secret_key,
        }
    }
}

/// The agent settings.
pub struct GetAgentSettings {
    pub guard: ManageGuard,
}

impl Processor<GetAgentSettings> for SettingsService {
    type Output = AgentConfig;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetAgentSettings", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetAgentSettings) -> Result<AgentConfig, Error> {
        Ok(self
            .config
            .process(LoadConfig::<AgentConfig>::new())
            .await?)
    }
}

/// Replace the agent settings. `InvalidInput` for a system prompt over
/// 16 000 characters, `max_turns` outside 1 to 32, `max_output_tokens`
/// outside 256 to 32 768, a default model that does not exist, or an
/// embedding model whose provider does not exist or offers no embeddings,
/// whose model ID is not 1 to 256 characters, whose dimensions are not 1 to
/// 8192, or whose price is over `i64::MAX`.
pub struct UpdateAgentSettings {
    pub guard: ManageGuard,
    pub value: AgentConfig,
}

impl Processor<UpdateAgentSettings> for SettingsService {
    type Output = AgentConfig;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateAgentSettings", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateAgentSettings) -> Result<AgentConfig, Error> {
        let value = input.value;
        let valid = value.system_prompt.chars().count() <= MAX_SYSTEM_PROMPT_CHARS
            && MAX_TURNS.contains(&value.max_turns)
            && MAX_OUTPUT_TOKENS.contains(&value.max_output_tokens);
        if !valid {
            return Err(base::Error::InvalidInput.into());
        }
        if let Some(model) = value.default_model
            && find_model(&self.db, model).await?.is_none()
        {
            return Err(base::Error::InvalidInput.into());
        }
        if let Some(embedding) = &value.embedding {
            self.check_embedding(embedding).await?;
        }
        self.updater
            .process(UpdateConfig {
                value: value.clone(),
                by: Some(input.guard.subject().caller.clone()),
            })
            .await?;
        Ok(value)
    }
}

impl SettingsService {
    /// `InvalidInput` unless `embedding` names an existing provider that
    /// offers embeddings, and its fields are in range.
    async fn check_embedding(&self, embedding: &EmbeddingConfig) -> Result<(), Error> {
        let model_chars = embedding.model.chars().count();
        let valid = (1..=MAX_EMBEDDING_MODEL_CHARS).contains(&model_chars)
            && embedding
                .dimensions
                .is_none_or(|dimensions| EMBEDDING_DIMENSIONS.contains(&dimensions))
            && i64::try_from(embedding.input_price).is_ok();
        if !valid {
            return Err(base::Error::InvalidInput.into());
        }
        let provider = self
            .db
            .process(FindProvider {
                id: ProviderId(embedding.provider),
            })
            .await?
            .ok_or(base::Error::InvalidInput)?;
        let api_key = provider_api_key(self.secret_key.as_deref(), &provider)?;
        match provider_config(&provider, api_key) {
            Some(ProviderConfig::OpenAi(_) | ProviderConfig::Gemini(_)) => Ok(()),
            _ => Err(base::Error::InvalidInput.into()),
        }
    }
}

/// The memory backend, as administrators see it: without its key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryBackendView {
    /// `false`: memory is off and the other fields are empty.
    pub configured: bool,
    pub base_url: String,
    pub bank_prefix: String,
    pub has_api_key: bool,
}

impl From<Option<MemoryBackendEntity>> for MemoryBackendView {
    fn from(row: Option<MemoryBackendEntity>) -> Self {
        row.map_or_else(Self::default, |row| Self {
            configured: true,
            base_url: row.base_url,
            bank_prefix: row.bank_prefix,
            has_api_key: row.api_key_encrypted.is_some(),
        })
    }
}

/// The memory backend.
pub struct GetMemoryBackend {
    pub guard: ManageGuard,
}

impl Processor<GetMemoryBackend> for SettingsService {
    type Output = MemoryBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetMemoryBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetMemoryBackend) -> Result<MemoryBackendView, Error> {
        Ok(self.db.process(FindMemoryBackend).await?.into())
    }
}

/// Whether `prefix` is 1 to 32 of `a-z`, `0-9` and `-`.
fn is_bank_prefix(prefix: &str) -> bool {
    !prefix.is_empty()
        && prefix.len() <= MAX_BANK_PREFIX_CHARS
        && prefix
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Set the memory backend, turning memory on. `api_key: None` keeps a
/// stored key; an empty one removes it. `InvalidInput` for a URL that is
/// not http(s) or a malformed bank prefix.
pub struct SetMemoryBackend {
    pub guard: ManageGuard,
    pub base_url: Url,
    pub api_key: Option<String>,
    pub bank_prefix: String,
}

impl Processor<SetMemoryBackend> for SettingsService {
    type Output = MemoryBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetMemoryBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetMemoryBackend) -> Result<MemoryBackendView, Error> {
        if !matches!(input.base_url.scheme(), "http" | "https")
            || !is_bank_prefix(&input.bank_prefix)
        {
            return Err(base::Error::InvalidInput.into());
        }
        let keep_key = input.api_key.is_none();
        let api_key = match input.api_key.as_deref().map(str::trim) {
            Some(text) if text.len() > MAX_API_KEY_BYTES => {
                return Err(base::Error::InvalidInput.into());
            }
            Some(text) if !text.is_empty() => {
                let key = self.secret_key.as_deref().ok_or_else(|| {
                    base::Error::BusinessPanic(anyhow!(
                        "MAILER_SECRET_KEY is unset; it is needed to store the memory backend's API key"
                    ))
                })?;
                Some(
                    ApiKey::encrypt(key, text, API_KEY_ASSOCIATED_DATA)
                        .map_err(|error| base::Error::Io(error.into()))?,
                )
            }
            _ => None,
        };
        let row = self
            .db
            .process(UpsertMemoryBackend {
                // `Url` keeps a trailing `/` on a bare host; requests append
                // their own path.
                base_url: input.base_url.as_str().trim_end_matches('/').to_owned(),
                api_key,
                keep_key,
                bank_prefix: input.bank_prefix,
                at: now_utc(),
            })
            .await?;
        Ok(Some(row).into())
    }
}

/// Remove the memory backend, turning memory off. Memories already kept
/// stay on the Hindsight server.
pub struct DeleteMemoryBackend {
    pub guard: ManageGuard,
}

impl Processor<DeleteMemoryBackend> for SettingsService {
    type Output = MemoryBackendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteMemoryBackend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteMemoryBackend) -> Result<MemoryBackendView, Error> {
        self.db.process(DeleteBackendRow).await?;
        Ok(MemoryBackendView::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_prefixes_are_short_lowercase_words() {
        assert!(is_bank_prefix("veritas-ai"));
        assert!(is_bank_prefix(&"a".repeat(32)));
        for prefix in ["", "Veritas", "a b", "a_b", &"a".repeat(33)] {
            assert!(!is_bank_prefix(prefix), "{prefix:?}");
        }
    }
}
