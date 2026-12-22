//! The `bookkeeping.category` table: the family's categories, two levels,
//! in an expense tree and an income tree.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct CategoryId(pub Uuid);

impl CategoryId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

text_enum! {
    /// Which tree a category is in; the transactions it may file.
    pub enum CategoryKind ("category kind") {
        Expense = "expense",
        Income = "income",
    }
}

/// A row of `bookkeeping.category`. A top-level category has no parent and
/// level 1; a child has a top-level parent of the same kind and level 2.
/// `name` is trimmed, 1 to 64 characters, unique among its siblings
/// whatever its case.
#[derive(Debug, Clone)]
pub struct CategoryEntity {
    pub id: CategoryId,
    pub kind: CategoryKind,
    /// `None` for a top-level category.
    pub parent_id: Option<CategoryId>,
    /// 1 or 2.
    pub level: i16,
    pub name: String,
    /// An Iconify icon name, `prefix:name`.
    pub icon: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for CategoryEntity {}

/// Every category: by kind, top-level ones before children, then by name.
#[derive(Debug, Clone, Copy)]
pub struct ListCategories;

impl Query for ListCategories {
    type Effect = Read<CategoryEntity>;
}

impl Execute<PgSource> for ListCategories {
    type Output = Vec<CategoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListCategories", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            SELECT "id" AS "id: CategoryId", "kind" AS "kind: CategoryKind",
                   "parent_id" AS "parent_id: CategoryId", "level", "name", "icon", "created_at"
            FROM "bookkeeping"."category" ORDER BY "kind", "level", lower("name")
            "#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The category `id`, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindCategory {
    pub id: CategoryId,
}

impl Query for FindCategory {
    type Effect = Read<CategoryEntity>;
}

impl Execute<PgSource> for FindCategory {
    type Output = Option<CategoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            SELECT "id" AS "id: CategoryId", "kind" AS "kind: CategoryKind",
                   "parent_id" AS "parent_id: CategoryId", "level", "name", "icon", "created_at"
            FROM "bookkeeping"."category" WHERE "id" = $1
            "#,
            self.id as CategoryId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Store a top-level category. A sibling's name is a unique violation.
#[derive(Debug, Clone)]
pub struct InsertTopCategory {
    pub id: CategoryId,
    pub kind: CategoryKind,
    pub name: String,
    pub icon: String,
}

impl Query for InsertTopCategory {
    type Effect = Write<CategoryEntity>;
}

impl Execute<PgSource> for InsertTopCategory {
    type Output = CategoryEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertTopCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            INSERT INTO "bookkeeping"."category" ("id", "kind", "level", "name", "icon")
            VALUES ($1, $2, 1, $3, $4)
            RETURNING "id" AS "id: CategoryId", "kind" AS "kind: CategoryKind",
                      "parent_id" AS "parent_id: CategoryId", "level", "name", "icon", "created_at"
            "#,
            self.id as CategoryId,
            self.kind as CategoryKind,
            self.name,
            self.icon,
        )
        .fetch_one(conn)
        .await
    }
}

/// Store a category under `parent`, of the parent's kind; `None` when
/// `parent` does not exist or is itself a child. A sibling's name is a
/// unique violation.
#[derive(Debug, Clone)]
pub struct InsertChildCategory {
    pub id: CategoryId,
    pub parent: CategoryId,
    pub name: String,
    pub icon: String,
}

impl Query for InsertChildCategory {
    type Effect = (Read<CategoryEntity>, Write<CategoryEntity>);
}

impl Execute<PgSource> for InsertChildCategory {
    type Output = Option<CategoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertChildCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            CategoryEntity,
            "sql/insert_child_category.sql",
            self.id as CategoryId,
            self.parent as CategoryId,
            self.name,
            self.icon,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Rename a category and change its icon; `None` when there is none. A
/// sibling's name is a unique violation.
#[derive(Debug, Clone)]
pub struct UpdateCategory {
    pub id: CategoryId,
    pub name: String,
    pub icon: String,
}

impl Query for UpdateCategory {
    type Effect = Write<CategoryEntity>;
}

impl Execute<PgSource> for UpdateCategory {
    type Output = Option<CategoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            UPDATE "bookkeeping"."category" SET "name" = $2, "icon" = $3 WHERE "id" = $1
            RETURNING "id" AS "id: CategoryId", "kind" AS "kind: CategoryKind",
                      "parent_id" AS "parent_id: CategoryId", "level", "name", "icon", "created_at"
            "#,
            self.id as CategoryId,
            self.name,
            self.icon,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete a category; its transactions and recurring payments become
/// uncategorized. Outputs whether there was one; a category with children
/// is a foreign-key violation.
#[derive(Debug, Clone, Copy)]
pub struct DeleteCategory {
    pub id: CategoryId,
}

impl Query for DeleteCategory {
    // The delete clears `category_id` of its transactions and payments.
    type Effect = (
        Write<CategoryEntity>,
        Write<super::transaction::TransactionEntity>,
        Write<super::recurring_payment::RecurringPaymentEntity>,
    );
}

impl Execute<PgSource> for DeleteCategory {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "bookkeeping"."category" WHERE "id" = $1"#,
            self.id as CategoryId,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
