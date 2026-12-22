//! `app.stream.api.BucketService`: the platform bucket's settings.

use crate::services::Manage;
use crate::services::bucket_settings::{BucketService, BucketView, GetBucket, SetBucket};
use app_protobuf::stream::api as pb;
use app_protobuf::stream::api::bucket_service_server::BucketService as BucketApi;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};
use url::Url;

/// The platform bucket's settings over gRPC.
#[derive(Clone)]
pub struct BucketRpc {
    buckets: BucketService,
    resolver: PermissionResolver,
}

impl BucketRpc {
    pub const fn new(buckets: BucketService, resolver: PermissionResolver) -> Self {
        Self { buckets, resolver }
    }
}

fn bucket(view: BucketView) -> pb::Bucket {
    pb::Bucket {
        configured: view.configured,
        endpoint: view.endpoint,
        region: view.region,
        bucket: view.bucket,
        path_style: view.path_style,
        access_key_id: view.access_key_id,
    }
}

#[tonic::async_trait]
impl BucketApi for BucketRpc {
    #[tracing::instrument(name = "grpc:BucketService.GetBucket", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_bucket(
        &self,
        request: Request<pb::GetBucketRequest>,
    ) -> Result<Response<pb::Bucket>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let view = self.buckets.process(GetBucket { guard }).await?;
        Ok(Response::new(bucket(view)))
    }

    #[tracing::instrument(name = "grpc:BucketService.SetBucket", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_bucket(
        &self,
        request: Request<pb::SetBucketRequest>,
    ) -> Result<Response<pb::Bucket>, Status> {
        let caller = base::rpc::caller(&request)?;
        let request = request.into_inner();
        let endpoint = Url::parse(request.endpoint.trim())
            .map_err(|_| Status::invalid_argument("invalid endpoint"))?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let view = self
            .buckets
            .process(SetBucket {
                guard,
                endpoint,
                region: request.region,
                bucket: request.bucket,
                path_style: request.path_style,
                access_key_id: request.access_key_id,
                secret_access_key: request.secret_access_key,
            })
            .await?;
        Ok(Response::new(bucket(view)))
    }
}
