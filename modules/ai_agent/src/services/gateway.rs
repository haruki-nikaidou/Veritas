//! `ModelGateway`: a model of the configured providers, connected through
//! rig with the provider's own key.

use crate::entities::db::model::FindModel;
use crate::entities::db::provider::{FindProvider, ProviderEntity};
use crate::error::Error;
use crate::utils::cost::Prices;
use anyhow::anyhow;
use kanau::processor::Processor;
use rig::DynModel;
use rig::catalog::Catalog;
use rig::operation::Completion;
use rig::providers::registry::ConnectOptions;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};

/// A model ready to be called, and what calling it is counted as.
#[derive(Debug, Clone)]
pub struct ResolvedModel {
    /// The provider's vendor.
    pub provider: String,
    /// The vendor's model ID.
    pub model: String,
    pub prices: Prices,
    pub handle: DynModel<Completion>,
}

/// Where models come from.
#[derive(Clone)]
enum Source {
    Database {
        db: Db<PgSource, ReadOnly>,
        secret_key: Option<Arc<Key256>>,
    },
    Fixed(ResolvedModel),
}

/// Connects the models runs use.
#[derive(Clone)]
pub struct ModelGateway {
    source: Source,
}

impl ModelGateway {
    /// The models of the database; `secret_key` decrypts their providers'
    /// keys.
    pub const fn new(db: Db<PgSource, ReadOnly>, secret_key: Option<Arc<Key256>>) -> Self {
        Self {
            source: Source::Database { db, secret_key },
        }
    }

    /// Always `model`, whatever is asked for. For tests.
    pub const fn fixed(model: ResolvedModel) -> Self {
        Self {
            source: Source::Fixed(model),
        }
    }
}

/// The key of `provider`, decrypted with `key`; a missing key or a
/// ciphertext under another key is a configuration error.
fn api_key(key: Option<&Key256>, provider: &ProviderEntity) -> Result<String, Error> {
    let key = key.ok_or_else(|| {
        base::Error::BusinessPanic(anyhow!(
            "MAILER_SECRET_KEY is unset; it is needed to decrypt AI provider API keys"
        ))
    })?;
    let plain = provider
        .api_key_encrypted
        .decrypt(key, &provider.id.api_key_associated_data())
        .map_err(|error| {
            base::Error::BusinessPanic(anyhow!(
                "the API key of AI provider {} does not decrypt: {error}",
                provider.id.0
            ))
        })?;
    Ok(plain.as_str().to_owned())
}

/// Model `model` connected, or [`Error::NoModel`] when it is `None`, gone
/// or disabled.
pub struct ResolveModel {
    pub model: Option<Uuid>,
}

impl Processor<ResolveModel> for ModelGateway {
    type Output = ResolvedModel;
    type Error = Error;

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: ResolveModel) -> Result<ResolvedModel, Error> {
        let (db, secret_key) = match &self.source {
            Source::Fixed(model) => return Ok(model.clone()),
            Source::Database { db, secret_key } => (db, secret_key),
        };
        let id = input.model.ok_or(Error::NoModel)?;
        let model = db
            .process(FindModel { id })
            .await?
            .filter(|model| model.enabled)
            .ok_or(Error::NoModel)?;
        let provider = db
            .process(FindProvider {
                id: model.provider_id,
            })
            .await?
            .ok_or(Error::NoModel)?;
        let mut options = ConnectOptions::new().api_key(api_key(secret_key.as_deref(), &provider)?);
        if let Some(url) = &provider.base_url {
            options = options.base_url(url.as_str());
        }
        let reference = format!("{}/{}", provider.vendor, model.model);
        let handle = Catalog::builtin()
            .connect_with(reference.as_str(), options)
            .map_err(|error| Error::Provider(error.to_string()))?;
        Ok(ResolvedModel {
            prices: model.prices(),
            provider: provider.vendor,
            model: model.model,
            handle,
        })
    }
}
