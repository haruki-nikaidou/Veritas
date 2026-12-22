//! `app.ai_agent.api.BugReportService`.

use crate::entities::db::bug_report::{BugReportEntity, BugReportSummary};
use crate::services::bug_report::{
    BugReportService, DeleteBugReport, GetBugReport, ListBugReports,
};
use crate::services::{ManageRule, UseRule};
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::bug_report_service_server::BugReportService as BugReportApi;
use app_protobuf::membership::api::PageRequest as WirePage;
use base::Error;
use base::rpc::convert::{timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::page::PageRequest;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// Agents' bug reports over gRPC: read and deleted here, filed and edited
/// only through [`Bugs`](crate::ai::Bugs).
#[derive(Clone)]
pub struct BugReportRpc {
    reports: BugReportService,
    resolver: PermissionResolver,
}

impl BugReportRpc {
    pub const fn new(reports: BugReportService, resolver: PermissionResolver) -> Self {
        Self { reports, resolver }
    }
}

/// The page a request asks for; an unset page is the first page of the
/// default size, an empty token the first page.
fn page(page: Option<&WirePage>) -> Result<PageRequest, Error> {
    let Some(page) = page else {
        return Ok(PageRequest::default());
    };
    let after = match page.page_token.as_str() {
        "" => None,
        token => Some(uuid(token)?),
    };
    Ok(PageRequest {
        size: page.page_size,
        after,
    })
}

fn summary(report: BugReportSummary) -> pb::BugReportSummary {
    pb::BugReportSummary {
        id: report.id.to_string(),
        title: report.title,
        created_at: Some(timestamp(report.created_at)),
    }
}

fn full(report: BugReportEntity) -> pb::BugReport {
    pb::BugReport {
        id: report.id.to_string(),
        title: report.title,
        body: report.body,
        created_at: Some(timestamp(report.created_at)),
    }
}

#[tonic::async_trait]
impl BugReportApi for BugReportRpc {
    #[tracing::instrument(name = "grpc:BugReportService.ListBugReports", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_bug_reports(
        &self,
        request: Request<pb::ListBugReportsRequest>,
    ) -> Result<Response<pb::ListBugReportsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let page = page(request.get_ref().page.as_ref())?;
        let guard = guard::<_, UseRule>(&self.resolver, caller, Organization).await?;
        let listed = self.reports.process(ListBugReports { guard, page }).await?;
        Ok(Response::new(pb::ListBugReportsResponse {
            next_page_token: listed.next.map(|id| id.to_string()).unwrap_or_default(),
            reports: listed.items.into_iter().map(summary).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:BugReportService.GetBugReport", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_bug_report(
        &self,
        request: Request<pb::GetBugReportRequest>,
    ) -> Result<Response<pb::BugReport>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, UseRule>(&self.resolver, caller, Organization).await?;
        let report = self.reports.process(GetBugReport { guard, id }).await?;
        Ok(Response::new(full(report)))
    }

    #[tracing::instrument(name = "grpc:BugReportService.DeleteBugReport", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_bug_report(
        &self,
        request: Request<pb::DeleteBugReportRequest>,
    ) -> Result<Response<pb::DeleteBugReportResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        self.reports.process(DeleteBugReport { guard, id }).await?;
        Ok(Response::new(pb::DeleteBugReportResponse {}))
    }
}
