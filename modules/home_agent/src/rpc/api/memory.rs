//! `app.home_agent.api.MemoryService`.

use super::use_guard;
use crate::entities::db::memory::{MemoryEntity, MemoryKind};
use crate::services::memory::{DeleteMemory, ListMemories, MemoryBank, SaveMemory};
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::memory_service_server::MemoryService as MemoryApi;
use base::rpc::convert::{timestamp, uuid};
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The member's records over gRPC.
#[derive(Clone)]
pub struct MemoryRpc {
    bank: MemoryBank,
    resolver: PermissionResolver,
}

impl MemoryRpc {
    pub const fn new(bank: MemoryBank, resolver: PermissionResolver) -> Self {
        Self { bank, resolver }
    }
}

/// The kind a wire value names; `None` for unspecified or unknown.
fn kind_of(value: i32) -> Option<MemoryKind> {
    match pb::MemoryKind::try_from(value).ok()? {
        pb::MemoryKind::Unspecified => None,
        pb::MemoryKind::Profile => Some(MemoryKind::Profile),
        pb::MemoryKind::Preference => Some(MemoryKind::Preference),
        pb::MemoryKind::Fact => Some(MemoryKind::Fact),
        pb::MemoryKind::Note => Some(MemoryKind::Note),
    }
}

const fn wire_kind(kind: MemoryKind) -> pb::MemoryKind {
    match kind {
        MemoryKind::Profile => pb::MemoryKind::Profile,
        MemoryKind::Preference => pb::MemoryKind::Preference,
        MemoryKind::Fact => pb::MemoryKind::Fact,
        MemoryKind::Note => pb::MemoryKind::Note,
    }
}

fn memory(row: MemoryEntity) -> pb::Memory {
    pb::Memory {
        id: row.id.to_string(),
        kind: wire_kind(row.kind).into(),
        key: row.key,
        content: row.content,
        pinned: row.pinned,
        updated_at: Some(timestamp(row.updated_at)),
    }
}

#[tonic::async_trait]
impl MemoryApi for MemoryRpc {
    #[tracing::instrument(name = "grpc:MemoryService.ListMemories", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_memories(
        &self,
        request: Request<pb::ListMemoriesRequest>,
    ) -> Result<Response<pb::ListMemoriesResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let kind = kind_of(request.get_ref().kind);
        let rows = self.bank.process(ListMemories { guard, kind }).await?;
        Ok(Response::new(pb::ListMemoriesResponse {
            memories: rows.into_iter().map(memory).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:MemoryService.SaveMemory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn save_memory(
        &self,
        request: Request<pb::SaveMemoryRequest>,
    ) -> Result<Response<pb::Memory>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let kind = kind_of(body.kind).ok_or(base::Error::InvalidInput)?;
        let row = self
            .bank
            .process(SaveMemory {
                guard,
                kind,
                key: body.key,
                content: body.content,
                pinned: body.pinned,
            })
            .await?;
        Ok(Response::new(memory(row)))
    }

    #[tracing::instrument(name = "grpc:MemoryService.DeleteMemory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_memory(
        &self,
        request: Request<pb::DeleteMemoryRequest>,
    ) -> Result<Response<pb::DeleteMemoryResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let id = uuid(&request.get_ref().id)?;
        let deleted = self.bank.process(DeleteMemory { guard, id }).await?;
        Ok(Response::new(pb::DeleteMemoryResponse { deleted }))
    }
}
