//! `ModelGateway`: a model of the configured providers, connected through
//! rig with the provider's own key.

use crate::entities::db::model::{FindModel, ListModels};
use crate::entities::db::provider::{FindProvider, ListProviders};
use crate::error::Error;
use crate::services::provider_api_key;
use crate::utils::cost::Prices;
use crate::utils::reasoning::{ReasoningLevels, levels_of, setting};
use kanau::processor::Processor;
use rig::DynModel;
use rig::catalog::Catalog;
use rig::completion::Reasoning;
use rig::operation::Completion;
use rig::providers::registry::ConnectOptions;
use std::collections::HashMap;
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

/// Model `model` connected, or [`Error::NoModel`] when it is `None`, gone
/// or disabled.
pub struct ResolveModel {
    pub model: Option<Uuid>,
}

impl Processor<ResolveModel> for ModelGateway {
    type Output = ResolvedModel;
    type Error = Error;

    #[tracing::instrument(name = "Service:ResolveModel", skip_all, err)]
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
        let mut options =
            ConnectOptions::new().api_key(provider_api_key(secret_key.as_deref(), &provider)?);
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

impl ResolvedModel {
    /// The setting thinking level `level` is on this model; `None` for a
    /// level it does not take, which leaves the model's own.
    pub fn reasoning(&self, level: &str) -> Option<Reasoning> {
        let reasoning = self
            .handle
            .spec()
            .and_then(|spec| setting(&spec.reasoning, level));
        if reasoning.is_none() {
            tracing::warn!(level, model = %self.model, "the model does not take a thinking level");
        }
        reasoning
    }

    /// Whether the model reads pictures. A model rig's catalog does not
    /// know is taken to: rig decides again when it sends one, and leaves a
    /// note in its place where it can't be read.
    pub fn reads_pictures(&self) -> bool {
        self.handle.spec().is_none_or(|spec| spec.input.image)
    }
}

/// A model members may pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnabledModel {
    pub id: Uuid,
    pub display_name: String,
    /// What rig's catalog knows of its thinking levels.
    pub reasoning: ReasoningLevels,
}

/// The enabled models, by display name. A fixed gateway has none.
pub struct EnabledModels;

impl Processor<EnabledModels> for ModelGateway {
    type Output = Vec<EnabledModel>;
    type Error = Error;

    #[tracing::instrument(name = "Service:EnabledModels", skip_all, err)]
    async fn process(&self, _: EnabledModels) -> Result<Vec<EnabledModel>, Error> {
        let Source::Database { db, .. } = &self.source else {
            return Ok(Vec::new());
        };
        let vendors: HashMap<_, _> = db
            .process(ListProviders)
            .await?
            .into_iter()
            .map(|provider| (provider.id, provider.vendor))
            .collect();
        Ok(db
            .process(ListModels)
            .await?
            .into_iter()
            .filter(|model| model.enabled)
            .map(|model| {
                let reasoning = vendors
                    .get(&model.provider_id)
                    .and_then(|vendor| {
                        Catalog::builtin()
                            .resolve(&format!("{vendor}/{}", model.model))
                            .ok()
                    })
                    .map(|resolved| levels_of(&resolved.spec.reasoning))
                    .unwrap_or_default();
                EnabledModel {
                    id: model.id,
                    display_name: model.display_name,
                    reasoning,
                }
            })
            .collect())
    }
}
