//! `EmbeddingService`: text embedded with the configured embedding model,
//! on the member's budget.

use crate::config::{AgentConfig, EmbeddingConfig};
use crate::entities::db::provider::{FindProvider, ProviderEntity, ProviderId};
use crate::error::{Error, provider_failure};
use crate::events::usage::{CallUsage, UsageRecorded};
use crate::services::provider::provider_config;
use crate::services::spend::{Allowance, SpendService};
use crate::services::{now, provider_api_key};
use crate::utils::cost::{Tokens, within_budget};
use crate::utils::period::hour_start_unix;
use base::events::Publisher;
use base::services::config::{ConfigLoader, LoadConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use rig::embeddings::EmbeddingResponse;
use rig::providers::registry::ProviderConfig;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// The most texts one call embeds.
const MAX_TEXTS: usize = 16;
/// Each text is cut to this many characters.
const MAX_TEXT_CHARS: usize = 8_000;

/// Embeds text for AI applications.
#[derive(Clone)]
pub struct EmbeddingService {
    db: Db<PgSource, ReadOnly>,
    secret_key: Option<Arc<Key256>>,
    config: ConfigLoader,
    spend: SpendService,
    publisher: Publisher,
}

impl EmbeddingService {
    /// `secret_key` decrypts the provider's key.
    pub const fn new(
        db: Db<PgSource, ReadOnly>,
        secret_key: Option<Arc<Key256>>,
        config: ConfigLoader,
        spend: SpendService,
        publisher: Publisher,
    ) -> Self {
        Self {
            db,
            secret_key,
            config,
            spend,
            publisher,
        }
    }
}

/// Embed `texts` for `member`, on their budget; `None` when no embedding
/// model is set. Each text is cut to its first 8 000 characters.
/// Unguarded: for AI applications' services, on behalf of a member they
/// already checked.
///
/// `InvalidInput` for 0 or more than 16 texts, [`Error::BudgetExhausted`]
/// when the month's budget is spent, and [`Error::Provider`] when the
/// provider fails or offers no embeddings.
pub struct Embed {
    pub member: MemberId,
    pub texts: Vec<String>,
}

/// What [`Embed`] answers.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedded {
    /// The model that wrote the vectors: `<provider>/<model>/<dimensions>`,
    /// `0` for the model's own width. Vectors of two references never
    /// compare.
    pub reference: String,
    /// One per text, in order.
    pub vectors: Vec<Vec<f32>>,
}

impl Processor<Embed> for EmbeddingService {
    type Output = Option<Embedded>;
    type Error = Error;

    #[tracing::instrument(name = "Service:Embed", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Embed) -> Result<Option<Embedded>, Error> {
        if input.texts.is_empty() || input.texts.len() > MAX_TEXTS {
            return Err(base::Error::InvalidInput.into());
        }
        let config = self
            .config
            .process(LoadConfig::<AgentConfig>::new())
            .await?;
        let Some(embedding) = config.embedding else {
            return Ok(None);
        };
        let allowance = self
            .spend
            .process(Allowance {
                member: input.member,
            })
            .await?;
        if !within_budget(allowance.spent_nano_usd, allowance.budget_micro_usd) {
            return Err(Error::BudgetExhausted);
        }
        let texts: Vec<String> = input
            .texts
            .into_iter()
            .map(|text| match text.char_indices().nth(MAX_TEXT_CHARS) {
                Some((end, _)) => text[..end].to_owned(),
                None => text,
            })
            .collect();
        let (vendor, response) = self.call(&embedding, texts).await?;
        if response.usage.input_tokens.is_some() {
            let tokens = Tokens::from_usage(&response.usage);
            let event = usage_event(input.member, vendor, &embedding, &tokens);
            if let Err(error) = self.publisher.publish(event).await {
                tracing::error!(%error, "an embedding call's usage was not published");
            }
        }
        Ok(Some(Embedded {
            reference: reference(&embedding),
            vectors: response
                .embeddings
                .into_iter()
                .map(|embedding| embedding.vec.into_iter().map(|x| x as f32).collect())
                .collect(),
        }))
    }
}

impl EmbeddingService {
    /// `texts` embedded with `embedding`'s model, and the provider's
    /// vendor.
    async fn call(
        &self,
        embedding: &EmbeddingConfig,
        texts: Vec<String>,
    ) -> Result<(String, EmbeddingResponse), Error> {
        let provider = self
            .db
            .process(FindProvider {
                id: ProviderId(embedding.provider),
            })
            .await?
            .ok_or_else(|| Error::Provider("the embedding model's provider is gone".into()))?;
        let api_key = provider_api_key(self.secret_key.as_deref(), &provider)?;
        let response = request(&provider, api_key, embedding, texts).await?;
        Ok((provider.vendor, response))
    }
}

/// `texts` embedded with `embedding`'s model by `provider`, whose key is
/// `api_key`.
#[tracing::instrument(
    name = "LLM:Embedding",
    skip_all,
    err,
    fields(
        gen_ai.provider.name = %provider.vendor,
        gen_ai.request.model = %embedding.model,
        gen_ai.usage.input_tokens = tracing::field::Empty,
        texts = texts.len(),
    )
)]
async fn request(
    provider: &ProviderEntity,
    api_key: String,
    embedding: &EmbeddingConfig,
    texts: Vec<String>,
) -> Result<EmbeddingResponse, Error> {
    let dimensions = embedding
        .dimensions
        .and_then(|dimensions| usize::try_from(dimensions).ok());
    let model = embedding.model.clone();
    let response = match provider_config(provider, api_key) {
        Some(ProviderConfig::OpenAi(config)) => {
            config
                .client()
                .embedding(model, dimensions)
                .call(texts)
                .await
        }
        Some(ProviderConfig::Gemini(config)) => {
            config
                .client()
                .embedding(model, dimensions)
                .call(texts)
                .await
        }
        _ => {
            return Err(Error::Provider(
                "the provider has no embedding models".into(),
            ));
        }
    };
    let response = response.map_err(|error| Error::Provider(provider_failure(&error.report())))?;
    if let Some(tokens) = response.usage.input_tokens {
        tracing::Span::current().record("gen_ai.usage.input_tokens", tokens);
    }
    Ok(response)
}

/// The reference of the vectors `embedding` writes.
fn reference(embedding: &EmbeddingConfig) -> String {
    format!(
        "{}/{}/{}",
        embedding.provider,
        embedding.model,
        embedding.dimensions.unwrap_or(0)
    )
}

/// The usage event of one embedding call of `member` to `vendor` that used
/// `tokens`: every input token at the one price an embedding model has.
fn usage_event(
    member: MemberId,
    vendor: String,
    embedding: &EmbeddingConfig,
    tokens: &Tokens,
) -> UsageRecorded {
    UsageRecorded {
        member_id: member.0,
        hour_unix: hour_start_unix(now()),
        provider: vendor,
        model: embedding.model.clone(),
        calls: vec![CallUsage {
            call_id: Uuid::now_v7(),
            cached_input_tokens: tokens.cached_input,
            cache_write_tokens: tokens.cache_write,
            input_tokens: tokens.input,
            output_tokens: tokens.output,
            cost_nano_usd: tokens.all_input().saturating_mul(embedding.input_price) / 1000,
        }],
    }
}
