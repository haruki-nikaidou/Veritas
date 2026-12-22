//! `app.torrent.api.CategoryService`.

use crate::entities::db::category::{CategoryEntity, CategoryId};
use crate::services::category::{
    CategoryName, CategoryService, CreateCategory, DeleteCategory, ListCategories, RenameCategory,
};
use crate::services::{Base, Manage};
use app_protobuf::torrent::api as pb;
use app_protobuf::torrent::api::category_service_server::CategoryService as CategoryApi;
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

fn category(row: CategoryEntity) -> pb::Category {
    pb::Category {
        id: row.id.0.to_string(),
        name: row.name,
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
    ) -> Result<Response<pb::CreateCategoryResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let name = CategoryName::parse(&request.get_ref().name)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let row = self
            .categories
            .process(CreateCategory { guard, name })
            .await?;
        Ok(Response::new(pb::CreateCategoryResponse {
            category: Some(category(row)),
        }))
    }

    #[tracing::instrument(name = "grpc:CategoryService.RenameCategory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn rename_category(
        &self,
        request: Request<pb::RenameCategoryRequest>,
    ) -> Result<Response<pb::RenameCategoryResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = CategoryId(uuid(&request.get_ref().id)?);
        let name = CategoryName::parse(&request.get_ref().name)?;
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        let row = self
            .categories
            .process(RenameCategory { guard, id, name })
            .await?;
        Ok(Response::new(pb::RenameCategoryResponse {
            category: Some(category(row)),
        }))
    }

    #[tracing::instrument(name = "grpc:CategoryService.DeleteCategory", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_category(
        &self,
        request: Request<pb::DeleteCategoryRequest>,
    ) -> Result<Response<pb::DeleteCategoryResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = CategoryId(uuid(&request.get_ref().id)?);
        let guard = guard::<_, Manage>(&self.resolver, caller, Organization).await?;
        self.categories
            .process(DeleteCategory { guard, id })
            .await?;
        Ok(Response::new(pb::DeleteCategoryResponse {}))
    }
}
