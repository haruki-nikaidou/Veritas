//! `app.ai_agent.api.ProviderService`.

use super::amount;
use crate::entities::db::model::ModelEntity;
use crate::entities::db::provider::ProviderId;
use crate::services::ManageRule;
use crate::services::provider::{
    CreateModel, CreateProvider, DeleteModel, DeleteProvider, ImportModels, ListProviders,
    ListVendors, ModelCandidate, ProviderService, ProviderView, ScanModels, UpdateModel,
    UpdateProvider,
};
use crate::utils::cost::Prices;
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::provider_service_server::ProviderService as ProviderApi;
use base::Error;
use base::rpc::convert::{timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};
use url::Url;

/// The providers and models over gRPC.
#[derive(Clone)]
pub struct ProviderRpc {
    providers: ProviderService,
    resolver: PermissionResolver,
}

impl ProviderRpc {
    pub const fn new(providers: ProviderService, resolver: PermissionResolver) -> Self {
        Self {
            providers,
            resolver,
        }
    }
}

fn model(row: ModelEntity) -> pb::Model {
    pb::Model {
        id: row.id.to_string(),
        provider_id: row.provider_id.0.to_string(),
        model: row.model,
        display_name: row.display_name,
        enabled: row.enabled,
        input_price: row.input_price,
        output_price: row.output_price,
        cached_input_price: row.cached_input_price,
        cache_write_price: row.cache_write_price,
    }
}

fn provider(view: ProviderView) -> pb::Provider {
    pb::Provider {
        id: view.id.0.to_string(),
        vendor: view.vendor,
        base_url: view.base_url,
        models: view.models.into_iter().map(model).collect(),
        created_at: Some(timestamp(view.created_at)),
        updated_at: Some(timestamp(view.updated_at)),
    }
}

/// A price as the API carries it; prices over `i64::MAX` don't occur.
fn price(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn candidate(candidate: ModelCandidate) -> pb::ModelCandidate {
    pb::ModelCandidate {
        model: candidate.model,
        display_name: candidate.display_name,
        prices: candidate.prices.map(|prices| pb::ModelPrices {
            input_price: price(prices.input),
            output_price: price(prices.output),
            cached_input_price: price(prices.cached_input),
            cache_write_price: price(prices.cache_write),
        }),
        deprecated: candidate.deprecated,
        added: candidate.added,
    }
}

/// A base URL; unset or empty is none.
fn base_url(text: Option<&str>) -> Result<Option<Url>, Error> {
    match text.map(str::trim) {
        Some(text) if !text.is_empty() => {
            Url::parse(text).map(Some).map_err(|_| Error::InvalidInput)
        }
        _ => Ok(None),
    }
}

fn prices(input: i64, output: i64, cached_input: i64, cache_write: i64) -> Result<Prices, Error> {
    Ok(Prices {
        input: amount(input)?,
        output: amount(output)?,
        cached_input: amount(cached_input)?,
        cache_write: amount(cache_write)?,
    })
}

#[tonic::async_trait]
impl ProviderApi for ProviderRpc {
    #[tracing::instrument(name = "grpc:ProviderService.ListVendors", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_vendors(
        &self,
        request: Request<pb::ListVendorsRequest>,
    ) -> Result<Response<pb::ListVendorsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let vendors = self.providers.process(ListVendors { guard }).await?;
        Ok(Response::new(pb::ListVendorsResponse {
            vendors: vendors.into_iter().map(str::to_owned).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:ProviderService.ListProviders", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_providers(
        &self,
        request: Request<pb::ListProvidersRequest>,
    ) -> Result<Response<pb::ListProvidersResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let providers = self.providers.process(ListProviders { guard }).await?;
        Ok(Response::new(pb::ListProvidersResponse {
            providers: providers.into_iter().map(provider).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:ProviderService.CreateProvider", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_provider(
        &self,
        request: Request<pb::CreateProviderRequest>,
    ) -> Result<Response<pb::Provider>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let base_url = base_url(body.base_url.as_deref())?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .providers
            .process(CreateProvider {
                guard,
                vendor: body.vendor,
                base_url,
                api_key: body.api_key,
            })
            .await?;
        Ok(Response::new(provider(view)))
    }

    #[tracing::instrument(name = "grpc:ProviderService.UpdateProvider", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_provider(
        &self,
        request: Request<pb::UpdateProviderRequest>,
    ) -> Result<Response<pb::Provider>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = ProviderId(uuid(&body.id)?);
        let base_url = base_url(body.base_url.as_deref())?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .providers
            .process(UpdateProvider {
                guard,
                id,
                base_url,
                api_key: body.api_key,
            })
            .await?;
        Ok(Response::new(provider(view)))
    }

    #[tracing::instrument(name = "grpc:ProviderService.DeleteProvider", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_provider(
        &self,
        request: Request<pb::DeleteProviderRequest>,
    ) -> Result<Response<pb::DeleteProviderResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = ProviderId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        self.providers.process(DeleteProvider { guard, id }).await?;
        Ok(Response::new(pb::DeleteProviderResponse {}))
    }

    #[tracing::instrument(name = "grpc:ProviderService.CreateModel", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_model(
        &self,
        request: Request<pb::CreateModelRequest>,
    ) -> Result<Response<pb::Model>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let provider = ProviderId(uuid(&body.provider_id)?);
        let prices = prices(
            body.input_price,
            body.output_price,
            body.cached_input_price,
            body.cache_write_price,
        )?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let row = self
            .providers
            .process(CreateModel {
                guard,
                provider,
                model: body.model,
                display_name: body.display_name,
                enabled: body.enabled,
                prices,
            })
            .await?;
        Ok(Response::new(model(row)))
    }

    #[tracing::instrument(name = "grpc:ProviderService.UpdateModel", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_model(
        &self,
        request: Request<pb::UpdateModelRequest>,
    ) -> Result<Response<pb::Model>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = uuid(&body.id)?;
        let prices = prices(
            body.input_price,
            body.output_price,
            body.cached_input_price,
            body.cache_write_price,
        )?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let row = self
            .providers
            .process(UpdateModel {
                guard,
                id,
                display_name: body.display_name,
                enabled: body.enabled,
                prices,
            })
            .await?;
        Ok(Response::new(model(row)))
    }

    #[tracing::instrument(name = "grpc:ProviderService.DeleteModel", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_model(
        &self,
        request: Request<pb::DeleteModelRequest>,
    ) -> Result<Response<pb::DeleteModelResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        self.providers.process(DeleteModel { guard, id }).await?;
        Ok(Response::new(pb::DeleteModelResponse {}))
    }

    #[tracing::instrument(name = "grpc:ProviderService.ScanModels", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn scan_models(
        &self,
        request: Request<pb::ScanModelsRequest>,
    ) -> Result<Response<pb::ScanModelsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let provider = ProviderId(uuid(&request.get_ref().provider_id)?);
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let models = self
            .providers
            .process(ScanModels { guard, provider })
            .await?;
        Ok(Response::new(pb::ScanModelsResponse {
            models: models.into_iter().map(candidate).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:ProviderService.ImportModels", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn import_models(
        &self,
        request: Request<pb::ImportModelsRequest>,
    ) -> Result<Response<pb::ImportModelsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let provider = ProviderId(uuid(&body.provider_id)?);
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let models = self
            .providers
            .process(ImportModels {
                guard,
                provider,
                models: body.models,
                display_name_prefix: body.display_name_prefix,
                enabled: body.enabled,
            })
            .await?;
        Ok(Response::new(pb::ImportModelsResponse {
            models: models.into_iter().map(model).collect(),
        }))
    }
}
