//! The categories members file torrents under.

use crate::entities::db::category::{
    CategoryEntity, CategoryId, DeleteCategory as DeleteCategoryRow, InsertCategory,
    ListCategories as ListCategoryRows, RenameCategory as RenameCategoryRow,
};
use crate::entities::db::torrent::TorrentsOfCategory;
use crate::error::Error;
use crate::services::catalog::CatalogService;
use crate::services::{BaseGuard, ManageGuard};
use kanau::processor::Processor;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_NAME_CHARS: usize = 64;

/// Lists and changes the categories.
#[derive(Clone)]
pub struct CategoryService {
    db: Db<PgSource, ReadWrite>,
    catalog: CatalogService,
}

impl CategoryService {
    pub const fn new(db: Db<PgSource, ReadWrite>, catalog: CatalogService) -> Self {
        Self { db, catalog }
    }
}

/// A category's name: trimmed, 1 to 64 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryName(String);

impl CategoryName {
    /// `InvalidInput` for a name that is empty or too long once trimmed.
    pub fn parse(name: &str) -> Result<Self, Error> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(Self(name.to_owned()))
    }
}

/// A unique violation is the name index: the table has no other.
fn name_taken(error: sqlx::Error) -> Error {
    match error {
        sqlx::Error::Database(error) if error.is_unique_violation() => Error::CategoryNameTaken,
        error => error.into(),
    }
}

/// Every category, ordered by name.
pub struct ListCategories {
    pub guard: BaseGuard,
}

impl Processor<ListCategories> for CategoryService {
    type Output = Vec<CategoryEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListCategories", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListCategories) -> Result<Vec<CategoryEntity>, Error> {
        Ok(self.db.process(ListCategoryRows).await?)
    }
}

/// Add a category. [`Error::CategoryNameTaken`] when another has the name,
/// whatever its case.
pub struct CreateCategory {
    pub guard: ManageGuard,
    pub name: CategoryName,
}

impl Processor<CreateCategory> for CategoryService {
    type Output = CategoryEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateCategory) -> Result<CategoryEntity, Error> {
        self.db
            .process(InsertCategory {
                id: CategoryId::generate(),
                name: input.name.0,
            })
            .await
            .map_err(name_taken)
    }
}

/// Rename a category. `NotFound` without it; [`Error::CategoryNameTaken`]
/// as for [`CreateCategory`].
pub struct RenameCategory {
    pub guard: ManageGuard,
    pub id: CategoryId,
    pub name: CategoryName,
}

impl Processor<RenameCategory> for CategoryService {
    type Output = CategoryEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:RenameCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RenameCategory) -> Result<CategoryEntity, Error> {
        let renamed = self
            .db
            .process(RenameCategoryRow {
                id: input.id,
                name: input.name.0,
            })
            .await
            .map_err(name_taken)?
            .ok_or(base::Error::NotFound)?;
        // Their documents carry the category's name.
        let torrents = self
            .db
            .process(TorrentsOfCategory {
                category_id: input.id,
            })
            .await?;
        self.catalog.reindex(torrents).await;
        Ok(renamed)
    }
}

/// Delete a category; its torrents become uncategorized. `NotFound` without
/// it.
pub struct DeleteCategory {
    pub guard: ManageGuard,
    pub id: CategoryId,
}

impl Processor<DeleteCategory> for CategoryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteCategory) -> Result<(), Error> {
        // Read first: the delete clears the column that names them.
        let torrents = self
            .db
            .process(TorrentsOfCategory {
                category_id: input.id,
            })
            .await?;
        if !self.db.process(DeleteCategoryRow { id: input.id }).await? {
            return Err(base::Error::NotFound.into());
        }
        self.catalog.reindex(torrents).await;
        Ok(())
    }
}
