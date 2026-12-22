//! `CategoryService`: the family's two-level categories.

use crate::entities::db::category::{
    CategoryEntity, CategoryId, CategoryKind, DeleteCategory as DeleteCategoryRow,
    InsertChildCategory, InsertTopCategory, ListCategories as ListRows,
    UpdateCategory as UpdateCategoryRow,
};
use crate::error::{Error, foreign_key, name_taken};
use crate::services::{BaseGuard, ControlGuard};
use crate::utils::text;
use kanau::processor::Processor;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Lists and changes the categories.
#[derive(Clone)]
pub struct CategoryService {
    db: Db<PgSource, ReadWrite>,
}

impl CategoryService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// A category's name, trimmed, 1 to 64 characters, and its icon, an
/// Iconify name; `InvalidInput` otherwise.
fn name_and_icon(name: &str, icon: &str) -> Result<(String, String), Error> {
    Ok((text::bounded(name, 1, 64)?, text::icon(icon)?))
}

/// Both trees: by kind, top-level ones before children, then by name.
pub struct ListCategories {
    pub guard: BaseGuard,
}

impl Processor<ListCategories> for CategoryService {
    type Output = Vec<CategoryEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListCategories", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListCategories) -> Result<Vec<CategoryEntity>, Error> {
        Ok(self.db.process(ListRows).await?)
    }
}

/// Add a category: top-level of `kind`, or under `parent` with the
/// parent's kind. [`Error::NameTaken`] when a sibling has the name;
/// `InvalidInput` when the parent is missing or itself a child.
pub struct CreateCategory {
    pub guard: BaseGuard,
    pub kind: CategoryKind,
    pub parent: Option<CategoryId>,
    pub name: String,
    pub icon: String,
}

impl Processor<CreateCategory> for CategoryService {
    type Output = CategoryEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: CreateCategory) -> Result<CategoryEntity, Error> {
        let (name, icon) = name_and_icon(&input.name, &input.icon)?;
        let id = CategoryId::generate();
        match input.parent {
            None => self
                .db
                .process(InsertTopCategory {
                    id,
                    kind: input.kind,
                    name,
                    icon,
                })
                .await
                .map_err(name_taken),
            Some(parent) => self
                .db
                .process(InsertChildCategory {
                    id,
                    parent,
                    name,
                    icon,
                })
                .await
                .map_err(name_taken)?
                .ok_or_else(|| base::Error::InvalidInput.into()),
        }
    }
}

/// Rename a category and change its icon. `NotFound` without it;
/// [`Error::NameTaken`] as for [`CreateCategory`].
pub struct UpdateCategory {
    pub guard: BaseGuard,
    pub id: CategoryId,
    pub name: String,
    pub icon: String,
}

impl Processor<UpdateCategory> for CategoryService {
    type Output = CategoryEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateCategory) -> Result<CategoryEntity, Error> {
        let (name, icon) = name_and_icon(&input.name, &input.icon)?;
        self.db
            .process(UpdateCategoryRow {
                id: input.id,
                name,
                icon,
            })
            .await
            .map_err(name_taken)?
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// Delete a category; its transactions and recurring payments become
/// uncategorized. `NotFound` without it; [`Error::CategoryHasChildren`]
/// while it has subcategories.
pub struct DeleteCategory {
    pub guard: ControlGuard,
    pub id: CategoryId,
}

impl Processor<DeleteCategory> for CategoryService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteCategory", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteCategory) -> Result<(), Error> {
        let deleted = self
            .db
            .process(DeleteCategoryRow { id: input.id })
            .await
            .map_err(|error| foreign_key(error, Error::CategoryHasChildren))?;
        if deleted {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}
