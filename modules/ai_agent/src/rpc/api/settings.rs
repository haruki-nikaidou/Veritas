//! `app.ai_agent.api.SettingsService`.

use crate::config::{AgentConfig, EmbeddingConfig};
use crate::rpc::api::{amount, wire};
use crate::services::ManageRule;
use crate::services::settings::{
    DeleteMemoryBackend, GetAgentSettings, GetMemoryBackend, MemoryBackendView, SetMemoryBackend,
    SettingsService, UpdateAgentSettings,
};
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::settings_service_server::SettingsService as SettingsApi;
use base::Error;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};
use url::Url;

/// The agent settings and the memory backend over gRPC.
#[derive(Clone)]
pub struct SettingsRpc {
    settings: SettingsService,
    resolver: PermissionResolver,
}

impl SettingsRpc {
    pub const fn new(settings: SettingsService, resolver: PermissionResolver) -> Self {
        Self { settings, resolver }
    }
}

fn agent_settings(config: AgentConfig) -> pb::AgentSettings {
    pb::AgentSettings {
        system_prompt: config.system_prompt,
        default_model_id: config.default_model.map(|id| id.to_string()),
        max_turns: config.max_turns,
        max_output_tokens: config.max_output_tokens,
        embedding: config.embedding.map(|embedding| pb::EmbeddingModel {
            provider_id: embedding.provider.to_string(),
            model: embedding.model,
            dimensions: embedding.dimensions,
            input_price: wire(embedding.input_price),
        }),
    }
}

fn embedding_config(embedding: pb::EmbeddingModel) -> Result<EmbeddingConfig, Error> {
    Ok(EmbeddingConfig {
        provider: uuid(&embedding.provider_id)?,
        model: embedding.model,
        dimensions: embedding.dimensions,
        input_price: amount(embedding.input_price)?,
    })
}

fn memory_backend(view: MemoryBackendView) -> pb::MemoryBackend {
    pb::MemoryBackend {
        configured: view.configured,
        base_url: view.base_url,
        bank_prefix: view.bank_prefix,
        has_api_key: view.has_api_key,
    }
}

#[tonic::async_trait]
impl SettingsApi for SettingsRpc {
    #[tracing::instrument(name = "grpc:SettingsService.GetAgentSettings", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_agent_settings(
        &self,
        request: Request<pb::GetAgentSettingsRequest>,
    ) -> Result<Response<pb::AgentSettings>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let config = self.settings.process(GetAgentSettings { guard }).await?;
        Ok(Response::new(agent_settings(config)))
    }

    #[tracing::instrument(name = "grpc:SettingsService.UpdateAgentSettings", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_agent_settings(
        &self,
        request: Request<pb::AgentSettings>,
    ) -> Result<Response<pb::AgentSettings>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let default_model = match body.default_model_id.as_deref() {
            Some(id) if !id.is_empty() => Some(uuid(id)?),
            _ => None,
        };
        let value = AgentConfig {
            system_prompt: body.system_prompt,
            default_model,
            max_turns: body.max_turns,
            max_output_tokens: body.max_output_tokens,
            embedding: body.embedding.map(embedding_config).transpose()?,
        };
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let config = self
            .settings
            .process(UpdateAgentSettings { guard, value })
            .await?;
        Ok(Response::new(agent_settings(config)))
    }

    #[tracing::instrument(name = "grpc:SettingsService.GetMemoryBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_memory_backend(
        &self,
        request: Request<pb::GetMemoryBackendRequest>,
    ) -> Result<Response<pb::MemoryBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self.settings.process(GetMemoryBackend { guard }).await?;
        Ok(Response::new(memory_backend(view)))
    }

    #[tracing::instrument(name = "grpc:SettingsService.SetMemoryBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_memory_backend(
        &self,
        request: Request<pb::SetMemoryBackendRequest>,
    ) -> Result<Response<pb::MemoryBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let base_url = Url::parse(body.base_url.trim()).map_err(|_| Error::InvalidInput)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self
            .settings
            .process(SetMemoryBackend {
                guard,
                base_url,
                api_key: body.api_key,
                bank_prefix: body.bank_prefix,
            })
            .await?;
        Ok(Response::new(memory_backend(view)))
    }

    #[tracing::instrument(name = "grpc:SettingsService.DeleteMemoryBackend", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_memory_backend(
        &self,
        request: Request<pb::DeleteMemoryBackendRequest>,
    ) -> Result<Response<pb::MemoryBackend>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let view = self.settings.process(DeleteMemoryBackend { guard }).await?;
        Ok(Response::new(memory_backend(view)))
    }
}
