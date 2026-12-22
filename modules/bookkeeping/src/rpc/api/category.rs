//! `app.bookkeeping.api.CategoryService`.

use super::convert::{category, category_kind, optional_uuid};
use crate::entities::db::category::{CategoryId, CategoryKind};
use crate::services::category::{
    CategoryService, CreateCategory, DeleteCategory, ListCategories, UpdateCategory,
};
use crate::services::{Base, Control};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::bookkeeping::api::category_service_server::CategoryService as CategoryApi;
use base::rpc::convert::uuid;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The categories over gRPC.
#[derive(Clone)]
pub struct CategoryRpc {
    categories: CategoryService,
    resolver: PermissionResolver,
}

impl CategoryRpc {
    pub const fn new(categories: CategoryService, resolver: PermissionResolver) -> Self {
        Self {
            categories,
            resolver,
        }
    }
}

#[tonic::async_trait]
impl CategoryApi for CategoryRpc {
    #[tracing::instrument(name = "grpc:CategoryService.ListCategories", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_categories(
        &self,
        request: Request<pb::ListCategoriesRequest>,
    ) -> Result<Response<pb::ListCategoriesResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let rows = self.categories.process(ListCategories { guard }).await?;
        Ok(Response::new(pb::ListCategoriesResponse {
            categories: rows.into_iter().map(category).collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:CategoryService.CreateCategory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_category(
        &self,
        request: Request<pb::CreateCategoryRequest>,
    ) -> Result<Response<pb::Category>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let parent = optional_uuid(body.parent_id.as_deref())?.map(CategoryId);
        // A child takes its parent's kind.
        let kind = match parent {
            Some(_) => CategoryKind::Expense,
            None => category_kind(body.kind)?,
        };
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let row = self
            .categories
            .process(CreateCategory {
                guard,
                kind,
                parent,
                name: body.name,
                icon: body.icon,
            })
            .await?;
        Ok(Response::new(category(row)))
    }

    #[tracing::instrument(name = "grpc:CategoryService.UpdateCategory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_category(
        &self,
        request: Request<pb::UpdateCategoryRequest>,
    ) -> Result<Response<pb::Category>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = CategoryId(uuid(&body.id)?);
        let guard = guard::<_, Base>(&self.resolver, caller, Organization).await?;
        let row = self
            .categories
            .process(UpdateCategory {
                guard,
                id,
                name: body.name,
                icon: body.icon,
            })
            .await?;
        Ok(Response::new(category(row)))
    }

    #[tracing::instrument(name = "grpc:CategoryService.DeleteCategory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_category(
        &self,
        request: Request<pb::DeleteCategoryRequest>,
    ) -> Result<Response<pb::DeleteCategoryResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = CategoryId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Control>(&self.resolver, caller, Organization).await?;
        self.categories
            .process(DeleteCategory { guard, id })
            .await?;
        Ok(Response::new(pb::DeleteCategoryResponse {}))
    }
}
