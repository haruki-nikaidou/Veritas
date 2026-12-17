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
    ApiKey, DeleteProvider as DeleteProviderRow, InsertProvider, ListProviders as ListProviderRows,
    ProviderEntity, ProviderId, UpdateProvider as UpdateProviderRow,
};
use crate::error::{Error, name_taken};
use crate::services::{ManageGuard, now_utc};
use crate::utils::cost::Prices;
use anyhow::anyhow;
use kanau::processor::Processor;
use rig::providers::registry::ProviderId as Vendor;
use std::collections::BTreeSet;
use std::sync::Arc;
use time::PrimitiveDateTime;
use type_safe_data::encryption::Key256;
use url::Url;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_DISPLAY_NAME_CHARS: usize = 128;
const MAX_MODEL_CHARS: usize = 256;
const MAX_API_KEY_BYTES: usize = 4096;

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

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, _: ListVendors) -> Result<Vec<&'static str>, Error> {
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

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, _: ListProviders) -> Result<Vec<ProviderView>, Error> {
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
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

    #[tracing::instrument(skip_all, err)]
    async fn process(&self, input: DeleteModel) -> Result<(), Error> {
        if !self.db.process(DeleteModelRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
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
}
