//! `ProviderService`: the LLM provider accounts the operator holds, and the
//! models members may use through them.
//!
//! An API key is write-only: it is encrypted here with the key of the
//! deployment's secrets at rest (`MAILER_SECRET_KEY`), bound to the
//! provider's ID, and no output carries it back.

use crate::entities::db::model::{
    DeleteModel as DeleteModelRow, FindModel, InsertModel, ListModels, ModelEntity,
    UpdateModel as UpdateModelRow,
};
use crate::entities::db::provider::{
    ApiKey, DeleteProvider as DeleteProviderRow, FindProvider, InsertProvider,
    ListProviders as ListProviderRows, ProviderEntity, ProviderId,
    UpdateProvider as UpdateProviderRow,
};
use crate::error::{Error, name_taken, provider_failure};
use crate::services::{ManageGuard, now_utc, provider_api_key};
use crate::utils::cost::{Prices, catalog_prices};
use anyhow::anyhow;
use kanau::processor::Processor;
use rig::catalog::{Catalog, Matched};
use rig::model::ModelList;
use rig::providers::registry::{ProviderConfig, ProviderId as Vendor};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use time::PrimitiveDateTime;
use type_safe_data::encryption::Key256;
use url::Url;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_DISPLAY_NAME_CHARS: usize = 128;
const MAX_MODEL_CHARS: usize = 256;
const MAX_API_KEY_BYTES: usize = 4096;
/// How long listing a provider's models may take, every page included.
const LIST_MODELS_TIMEOUT: Duration = Duration::from_secs(30);

/// Creates, changes, lists and deletes providers and models.
#[derive(Clone)]
pub struct ProviderService {
    db: Db<PgSource, ReadWrite>,
    secret_key: Option<Arc<Key256>>,
}

impl ProviderService {
    /// `secret_key` is `MAILER_SECRET_KEY`; `None` while it is unset, which
    /// refuses to store an API key.
    pub const fn new(db: Db<PgSource, ReadWrite>, secret_key: Option<Arc<Key256>>) -> Self {
        Self { db, secret_key }
    }

    fn key(&self) -> Result<&Key256, Error> {
        self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed to store AI provider API keys"
            ))
            .into()
        })
    }
}

/// `secret` encrypted with `key` for provider `id`.
fn encrypt(key: &Key256, id: ProviderId, secret: &str) -> Result<ApiKey, Error> {
    ApiKey::encrypt(key, secret, &id.api_key_associated_data())
        .map_err(|error| base::Error::Io(error.into()).into())
}

/// Whether rig can connect to `vendor` by itself.
pub fn is_known_vendor(vendor: &str) -> bool {
    Vendor::catalog(vendor).is_some_and(|provider| provider.is_registered())
}

/// A trimmed API key, 1 to 4096 bytes; `InvalidInput` otherwise.
fn api_key(text: &str) -> Result<&str, Error> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_API_KEY_BYTES {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(text)
}

/// An http(s) base URL.
fn base_url(url: Option<Url>) -> Result<Option<String>, Error> {
    match url {
        Some(url) if matches!(url.scheme(), "http" | "https") => Ok(Some(url.into())),
        Some(_) => Err(base::Error::InvalidInput.into()),
        None => Ok(None),
    }
}

/// `text` trimmed, 1 to `max` characters; `InvalidInput` otherwise.
fn bounded(text: &str, max: usize) -> Result<String, Error> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > max {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(text.to_owned())
}

/// Prices the table can store.
fn checked(prices: Prices) -> Result<Prices, Error> {
    let fits = |price: u64| i64::try_from(price).is_ok();
    if [
        prices.input,
        prices.output,
        prices.cached_input,
        prices.cache_write,
    ]
    .into_iter()
    .all(fits)
    {
        Ok(prices)
    } else {
        Err(base::Error::InvalidInput.into())
    }
}

/// A provider as administrators see it: without its API key.
#[derive(Debug, Clone)]
pub struct ProviderView {
    pub id: ProviderId,
    pub vendor: String,
    pub base_url: Option<String>,
    /// Ordered by display name.
    pub models: Vec<ModelEntity>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub updated_at: PrimitiveDateTime,
}

impl ProviderView {
    fn new(row: ProviderEntity, models: Vec<ModelEntity>) -> Self {
        Self {
            id: row.id,
            vendor: row.vendor,
            base_url: row.base_url,
            models,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// The vendors a provider can be created for, sorted.
pub struct ListVendors {
    pub guard: ManageGuard,
}

impl Processor<ListVendors> for ProviderService {
    type Output = Vec<&'static str>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListVendors", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListVendors) -> Result<Vec<&'static str>, Error> {
        let vendors: BTreeSet<&'static str> = Vendor::all()
            .filter(Vendor::is_registered)
            .map(|provider| provider.vendor())
            .collect();
        Ok(vendors.into_iter().collect())
    }
}

/// Every provider with its models, ordered by vendor.
pub struct ListProviders {
    pub guard: ManageGuard,
}

impl Processor<ListProviders> for ProviderService {
    type Output = Vec<ProviderView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListProviders", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListProviders) -> Result<Vec<ProviderView>, Error> {
        let providers = self.db.process(ListProviderRows).await?;
        let mut models = self.db.process(ListModels).await?;
        Ok(providers
            .into_iter()
            .map(|provider| {
                let (own, rest) = models
                    .drain(..)
                    .partition(|model| model.provider_id == provider.id);
                models = rest;
                ProviderView::new(provider, own)
            })
            .collect())
    }
}

/// Add a provider. `InvalidInput` for a vendor rig can't connect to by
/// itself, an empty key or a base URL that is not http(s);
/// [`Error::NameTaken`] when the vendor has a provider already.
pub struct CreateProvider {
    pub guard: ManageGuard,
    pub vendor: String,
    pub base_url: Option<Url>,
    pub api_key: String,
}

impl Processor<CreateProvider> for ProviderService {
    type Output = ProviderView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateProvider", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateProvider) -> Result<ProviderView, Error> {
        let vendor = input.vendor.trim();
        if !is_known_vendor(vendor) {
            return Err(base::Error::InvalidInput.into());
        }
        let base_url = base_url(input.base_url)?;
        // The key is bound to the ID, so the ID exists before the row.
        let id = ProviderId::generate();
        let api_key = encrypt(self.key()?, id, api_key(&input.api_key)?)?;
        let row = self
            .db
            .process(InsertProvider {
                id,
                vendor: vendor.to_owned(),
                base_url,
                api_key,
            })
            .await
            .map_err(name_taken)?;
        Ok(ProviderView::new(row, Vec::new()))
    }
}

/// Change provider `id`'s base URL, and its key unless `api_key` is
/// `None`. `NotFound` for an unknown one.
pub struct UpdateProvider {
    pub guard: ManageGuard,
    pub id: ProviderId,
    pub base_url: Option<Url>,
    pub api_key: Option<String>,
}

impl Processor<UpdateProvider> for ProviderService {
    type Output = ProviderView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateProvider", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateProvider) -> Result<ProviderView, Error> {
        let base_url = base_url(input.base_url)?;
        let api_key = match input.api_key.as_deref() {
            Some(text) => Some(encrypt(self.key()?, input.id, api_key(text)?)?),
            None => None,
        };
        let row = self
            .db
            .process(UpdateProviderRow {
                id: input.id,
                base_url,
                api_key,
                at: now_utc(),
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let models = self
            .db
            .process(ListModels)
            .await?
            .into_iter()
            .filter(|model| model.provider_id == row.id)
            .collect();
        Ok(ProviderView::new(row, models))
    }
}

/// Delete provider `id` and its models; recorded usage stays. `NotFound`
/// for an unknown one.
pub struct DeleteProvider {
    pub guard: ManageGuard,
    pub id: ProviderId,
}

impl Processor<DeleteProvider> for ProviderService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteProvider", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteProvider) -> Result<(), Error> {
        if !self.db.process(DeleteProviderRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

/// Add a model to `provider`. `NotFound` for an unknown provider,
/// [`Error::NameTaken`] when it has the model already.
pub struct CreateModel {
    pub guard: ManageGuard,
    pub provider: ProviderId,
    /// The vendor's model ID.
    pub model: String,
    pub display_name: String,
    pub enabled: bool,
    pub prices: Prices,
}

impl Processor<CreateModel> for ProviderService {
    type Output = ModelEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateModel", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateModel) -> Result<ModelEntity, Error> {
        let row = InsertModel {
            id: Uuid::now_v7(),
            provider_id: input.provider,
            model: bounded(&input.model, MAX_MODEL_CHARS)?,
            display_name: bounded(&input.display_name, MAX_DISPLAY_NAME_CHARS)?,
            enabled: input.enabled,
            prices: checked(input.prices)?,
        };
        self.db.process(row).await.map_err(|error| match &error {
            sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                base::Error::NotFound.into()
            }
            _ => name_taken(error),
        })
    }
}

/// Change model `id`; its provider and model ID stay. `NotFound` for an
/// unknown one.
pub struct UpdateModel {
    pub guard: ManageGuard,
    pub id: Uuid,
    pub display_name: String,
    pub enabled: bool,
    pub prices: Prices,
}

impl Processor<UpdateModel> for ProviderService {
    type Output = ModelEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateModel", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateModel) -> Result<ModelEntity, Error> {
        let row = UpdateModelRow {
            id: input.id,
            display_name: bounded(&input.display_name, MAX_DISPLAY_NAME_CHARS)?,
            enabled: input.enabled,
            prices: checked(input.prices)?,
            at: now_utc(),
        };
        Ok(self.db.process(row).await?.ok_or(base::Error::NotFound)?)
    }
}

/// Delete model `id`. `NotFound` for an unknown one. A default model that
/// is gone makes runs fail until another is chosen.
pub struct DeleteModel {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<DeleteModel> for ProviderService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteModel", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteModel) -> Result<(), Error> {
        if !self.db.process(DeleteModelRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}

/// A model a provider lists, as [`ScanModels`] offers it to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelCandidate {
    /// The vendor's model ID.
    pub model: String,
    /// rig's catalog name of the model ID, else the provider's, else the ID.
    pub display_name: String,
    /// rig's catalog prices; `None` for a model it doesn't price.
    pub prices: Option<Prices>,
    /// rig's catalog marks the model deprecated.
    pub deprecated: bool,
    /// The provider has the model already.
    pub added: bool,
}

/// The models provider `provider` lists that may call tools, by model ID.
/// Adds nothing. `NotFound` for an unknown provider, [`Error::Provider`]
/// when it can't be reached in time or refuses its key.
pub struct ScanModels {
    pub guard: ManageGuard,
    pub provider: ProviderId,
}

impl Processor<ScanModels> for ProviderService {
    type Output = Vec<ModelCandidate>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ScanModels", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ScanModels) -> Result<Vec<ModelCandidate>, Error> {
        self.scan(input.provider).await
    }
}

/// Add the models `models` names to provider `provider`, as
/// [`ScanModels`] offers them: named `display_name_prefix` followed by
/// their name, at rig's catalog prices, enabled when `enabled` is. A model
/// the catalog doesn't price is added disabled, at price 0. One the
/// provider has already is skipped. The added models, by model ID.
/// `InvalidInput` for no model, one the scan doesn't offer, or a name over
/// 128 characters; `NotFound` and [`Error::Provider`] as [`ScanModels`].
pub struct ImportModels {
    pub guard: ManageGuard,
    pub provider: ProviderId,
    pub models: Vec<String>,
    pub display_name_prefix: String,
    pub enabled: bool,
}

impl Processor<ImportModels> for ProviderService {
    type Output = Vec<ModelEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ImportModels", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ImportModels) -> Result<Vec<ModelEntity>, Error> {
        let wanted: BTreeSet<&str> = input.models.iter().map(String::as_str).collect();
        if wanted.is_empty() {
            return Err(base::Error::InvalidInput.into());
        }
        let candidates = self.scan(input.provider).await?;
        let picked: Vec<&ModelCandidate> = candidates
            .iter()
            .filter(|candidate| wanted.contains(candidate.model.as_str()))
            .collect();
        if picked.len() != wanted.len() {
            return Err(base::Error::InvalidInput.into());
        }
        let rows = picked
            .into_iter()
            .filter(|candidate| !candidate.added)
            .map(|candidate| {
                import_row(
                    input.provider,
                    candidate,
                    &input.display_name_prefix,
                    input.enabled,
                )
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let mut added = Vec::with_capacity(rows.len());
        for row in rows {
            match self.db.process(row).await.map_err(name_taken) {
                Ok(model) => added.push(model),
                // Added since the scan.
                Err(Error::NameTaken) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(added)
    }
}

impl ProviderService {
    /// What [`ScanModels`] returns for provider `id`.
    async fn scan(&self, id: ProviderId) -> Result<Vec<ModelCandidate>, Error> {
        let provider = self
            .db
            .process(FindProvider { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        let vendor = Vendor::catalog(&provider.vendor)
            .filter(Vendor::is_registered)
            .ok_or_else(|| Error::Provider(format!("rig can't connect to {}", provider.vendor)))?;
        let api_key = provider_api_key(self.secret_key.as_deref(), &provider)?;
        let listed = list_models(vendor, provider.base_url.as_deref(), api_key).await?;
        let added: Vec<ModelEntity> = self
            .db
            .process(ListModels)
            .await?
            .into_iter()
            .filter(|model| model.provider_id == id)
            .collect();
        Ok(candidates(vendor, listed, Catalog::builtin(), &added))
    }
}

/// The rig configuration of `provider` with `api_key`, at its base URL when
/// it has one; `None` when rig can't connect to its vendor.
pub(crate) fn provider_config(
    provider: &ProviderEntity,
    api_key: String,
) -> Option<ProviderConfig> {
    let config = Vendor::catalog(&provider.vendor)
        .filter(Vendor::is_registered)?
        .config(api_key)?;
    Some(match &provider.base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    })
}

/// Every model `vendor` lists at `base_url` (`None`: its own API) to the
/// holder of `api_key`, within [`LIST_MODELS_TIMEOUT`].
#[tracing::instrument(
    name = "HTTP:Provider.list_models",
    skip_all,
    err,
    fields(gen_ai.provider.name = vendor.vendor())
)]
async fn list_models(
    vendor: Vendor,
    base_url: Option<&str>,
    api_key: String,
) -> Result<ModelList, Error> {
    let config = vendor
        .config(api_key)
        .ok_or_else(|| Error::Provider(format!("rig can't configure {}", vendor.vendor())))?;
    let config = match base_url {
        Some(url) => config.with_base_url(url),
        None => config,
    };
    let listing = async {
        match config {
            ProviderConfig::OpenAi(config) => config.client().list_models().await,
            ProviderConfig::Anthropic(config) => config.client().list_models().await,
            ProviderConfig::Gemini(config) => config.client().list_models().await,
        }
    };
    tokio::time::timeout(LIST_MODELS_TIMEOUT, listing)
        .await
        .map_err(|_| Error::Provider("listing the models timed out".to_owned()))?
        .map_err(|error| Error::Provider(provider_failure(&error.report())))
}

/// The models of `listed` that may call tools, by model ID, with what
/// `catalog` knows of `vendor`'s, each marked `added` when `added` has it.
fn candidates(
    vendor: Vendor,
    listed: ModelList,
    catalog: &Catalog,
    added: &[ModelEntity],
) -> Vec<ModelCandidate> {
    let mut found = BTreeMap::new();
    for info in listed {
        let resolved = catalog.get(vendor, &info.id);
        let spec = resolved.as_ref().map(|resolved| resolved.spec);
        if info.supports_tool_calls == Some(false) || spec.is_some_and(|spec| !spec.tools) {
            continue;
        }
        // A dated snapshot keeps a name of its own, apart from its base model.
        let display_name = match &resolved {
            Some(resolved) if resolved.matched == Matched::Exact => {
                resolved.spec.display_name.clone()
            }
            _ => info.display_name().to_owned(),
        };
        let candidate = ModelCandidate {
            display_name,
            prices: spec
                .and_then(|spec| spec.pricing.as_ref())
                .and_then(catalog_prices),
            deprecated: spec.is_some_and(|spec| spec.deprecated),
            added: added.iter().any(|model| model.model == info.id),
            model: info.id,
        };
        found.entry(candidate.model.clone()).or_insert(candidate);
    }
    found.into_values().collect()
}

/// The row adding `candidate` to `provider`, named `prefix` followed by its
/// name; enabled when `enabled` is and the candidate has prices.
fn import_row(
    provider: ProviderId,
    candidate: &ModelCandidate,
    prefix: &str,
    enabled: bool,
) -> Result<InsertModel, Error> {
    Ok(InsertModel {
        id: Uuid::now_v7(),
        provider_id: provider,
        model: bounded(&candidate.model, MAX_MODEL_CHARS)?,
        display_name: bounded(
            &format!("{prefix}{}", candidate.display_name),
            MAX_DISPLAY_NAME_CHARS,
        )?,
        enabled: enabled && candidate.prices.is_some(),
        prices: candidate.prices.unwrap_or_default(),
    })
}

/// Model `id`, for the settings' check of the default model.
pub(crate) async fn find_model(
    db: &Db<PgSource, ReadWrite>,
    id: Uuid,
) -> Result<Option<ModelEntity>, Error> {
    Ok(db.process(FindModel { id }).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_vendors_rig_connects_to_are_known() {
        assert!(is_known_vendor("anthropic"));
        assert!(is_known_vendor("openrouter"));
        assert!(!is_known_vendor("aws_bedrock"));
        assert!(!is_known_vendor("no-such-vendor"));
    }

    fn openai() -> Vendor {
        Vendor::catalog("openai").unwrap()
    }

    fn catalog() -> Catalog {
        let mut catalog = Catalog::default();
        catalog.insert(
            rig::catalog::ModelSpec::new(openai(), "gpt-x")
                .with_display_name("GPT X")
                .with_tools(true)
                .with_pricing(rig::catalog::Pricing::new(1.0, 8.0).with_cache_read(0.1)),
        );
        catalog.insert(
            rig::catalog::ModelSpec::new(openai(), "embed-x")
                .with_display_name("Embed X")
                .with_tools(false),
        );
        catalog
    }

    fn candidate(model: &str) -> ModelCandidate {
        ModelCandidate {
            model: model.to_owned(),
            display_name: "GPT X".to_owned(),
            prices: None,
            deprecated: false,
            added: false,
        }
    }

    #[test]
    fn candidates_join_the_catalog_and_drop_models_without_tools() {
        let mut unknown_without_tools = rig::model::ModelInfo::from_id("tts-x");
        unknown_without_tools.supports_tool_calls = Some(false);
        let listed = ModelList::new(vec![
            rig::model::ModelInfo::from_id("gpt-x-2026-01-01"),
            rig::model::ModelInfo::new("local-x", "Local X"),
            rig::model::ModelInfo::from_id("embed-x"),
            unknown_without_tools,
            rig::model::ModelInfo::from_id("gpt-x"),
            rig::model::ModelInfo::from_id("gpt-x"),
        ]);
        let found = candidates(openai(), listed, &catalog(), &[]);
        let prices = Some(Prices {
            input: 1_000_000,
            output: 8_000_000,
            cached_input: 100_000,
            cache_write: 1_000_000,
        });
        assert_eq!(
            found,
            vec![
                ModelCandidate {
                    model: "gpt-x".to_owned(),
                    display_name: "GPT X".to_owned(),
                    prices,
                    deprecated: false,
                    added: false,
                },
                ModelCandidate {
                    model: "gpt-x-2026-01-01".to_owned(),
                    display_name: "gpt-x-2026-01-01".to_owned(),
                    prices,
                    deprecated: false,
                    added: false,
                },
                ModelCandidate {
                    model: "local-x".to_owned(),
                    display_name: "Local X".to_owned(),
                    prices: None,
                    deprecated: false,
                    added: false,
                },
            ]
        );
    }

    #[test]
    fn an_imported_model_is_prefixed_and_unpriced_ones_stay_disabled() {
        let provider = ProviderId::generate();
        let unpriced = import_row(provider, &candidate("gpt-x"), "openai: ", true).unwrap();
        assert_eq!(unpriced.display_name, "openai: GPT X");
        assert!(!unpriced.enabled);
        assert_eq!(unpriced.prices, Prices::default());

        let priced = ModelCandidate {
            prices: Some(Prices {
                input: 1,
                ..Prices::default()
            }),
            ..candidate("gpt-x")
        };
        assert!(import_row(provider, &priced, "", true).unwrap().enabled);
        assert!(!import_row(provider, &priced, "", false).unwrap().enabled);
    }

    #[test]
    fn an_imported_name_over_the_limit_is_refused() {
        let prefix = "p".repeat(MAX_DISPLAY_NAME_CHARS);
        assert!(import_row(ProviderId::generate(), &candidate("gpt-x"), &prefix, true).is_err());
    }
}
