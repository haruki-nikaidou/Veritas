//! `app.torrent.api.LayoutService`.

use crate::services::Base;
use crate::services::layout::{GetLayout, LayoutService, SetLayout, TableLayout};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::layout_service_server::LayoutService as LayoutApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The members' table layouts over gRPC.
#[derive(Clone)]
pub struct LayoutRpc {
    layouts: LayoutService,
    resolver: PermissionResolver,
}

impl LayoutRpc {
    pub const fn new(layouts: LayoutService, resolver: PermissionResolver) -> Self {
        Self { layouts, resolver }
    }
}

fn table_layout(layout: TableLayout) -> pb::TableLayout {
    let (columns, widths) = layout.into_parts();
    pb::TableLayout {
        columns,
        widths: widths.into_iter().collect(),
    }
}

#[tonic::async_trait]
impl LayoutApi for LayoutRpc {
    #[tracing::instrument(name = "grpc:LayoutService.GetTableLayout", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_table_layout(
        &self,
        request: Request<pb::GetTableLayoutRequest>,
    ) -> Result<Response<pb::GetTableLayoutResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let layout = self.layouts.process(GetLayout { guard }).await?;
        Ok(Response::new(pb::GetTableLayoutResponse {
            layout: layout.map(table_layout),
        }))
    }

    #[tracing::instrument(name = "grpc:LayoutService.SetTableLayout", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_table_layout(
        &self,
        request: Request<pb::SetTableLayoutRequest>,
    ) -> Result<Response<pb::SetTableLayoutResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let layout = request.into_inner().layout.ok_or(Error::InvalidInput)?;
        let layout = TableLayout::parse(layout.columns, layout.widths)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        self.layouts.process(SetLayout { guard, layout }).await?;
        Ok(Response::new(pb::SetTableLayoutResponse {}))
    }
}
