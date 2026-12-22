//! `app.bookkeeping.api.StatisticsService`.

use super::convert::{category_kind_wire, date, optional_uuid};
use crate::services::reach;
use crate::services::statistics::{GetStatistics, StatisticsService};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::statistics_service_server::StatisticsService as StatisticsApi;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The statistics over gRPC.
#[derive(Clone)]
pub struct StatisticsRpc {
    statistics: StatisticsService,
    resolver: PermissionResolver,
}

impl StatisticsRpc {
    pub const fn new(statistics: StatisticsService, resolver: PermissionResolver) -> Self {
        Self {
            statistics,
            resolver,
        }
    }
}

#[tonic::async_trait]
impl StatisticsApi for StatisticsRpc {
    #[tracing::instrument(name = "grpc:StatisticsService.GetStatistics", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_statistics(
        &self,
        request: Request<pb::GetStatisticsRequest>,
    ) -> Result<Response<pb::GetStatisticsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.get_ref();
        let owner = optional_uuid(body.owner_id.as_deref())?.map(MemberId);
        let from = date(&body.from)?;
        let to = date(&body.to)?;
        let reach = reach(&self.resolver, caller, body.all).await?;
        let statistics = self
            .statistics
            .process(GetStatistics {
                reach,
                owner,
                from,
                to,
            })
            .await?;
        Ok(Response::new(pb::GetStatisticsResponse {
            base_currency: statistics
                .base_currency
                .map(|code| code.0)
                .unwrap_or_default(),
            totals: statistics
                .totals
                .into_iter()
                .map(|total| pb::MonthlyTotal {
                    month: format!(
                        "{:04}-{:02}",
                        total.month.year(),
                        u8::from(total.month.month())
                    ),
                    kind: category_kind_wire(total.kind).into(),
                    category_id: total.category_id.map(|id| id.0.to_string()),
                    currency: total.currency.0,
                    amount: total.amount,
                    base_amount: total.base_amount,
                })
                .collect(),
        }))
    }
}
