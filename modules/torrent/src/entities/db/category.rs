//! The `torrent.category` table: the categories members file torrents
//! under. Not qBittorrent's categories.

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

/// A row of `torrent.category`. `name` is trimmed, 1 to 64 characters, and
/// unique whatever its case.
#[derive(Debug, Clone)]
pub struct CategoryEntity {
    pub id: CategoryId,
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for CategoryEntity {}

/// Every category, ordered by name.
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
            SELECT "id" AS "id: CategoryId", "name", "created_at"
            FROM "torrent"."category" ORDER BY lower("name")
            "#,
        )
        .fetch_all(conn)
        .await
    }
}

/// Store a category. A taken name is a unique violation.
#[derive(Debug, Clone)]
pub struct InsertCategory {
    pub id: CategoryId,
    pub name: String,
}

impl Query for InsertCategory {
    type Effect = Write<CategoryEntity>;
}

impl Execute<PgSource> for InsertCategory {
    type Output = CategoryEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            INSERT INTO "torrent"."category" ("id", "name") VALUES ($1, $2)
            RETURNING "id" AS "id: CategoryId", "name", "created_at"
            "#,
            self.id as CategoryId,
            self.name,
        )
        .fetch_one(conn)
        .await
    }
}

/// Rename a category; `None` when there is none. A taken name is a unique
/// violation.
#[derive(Debug, Clone)]
pub struct RenameCategory {
    pub id: CategoryId,
    pub name: String,
}

impl Query for RenameCategory {
    type Effect = Write<CategoryEntity>;
}

impl Execute<PgSource> for RenameCategory {
    type Output = Option<CategoryEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RenameCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CategoryEntity,
            r#"
            UPDATE "torrent"."category" SET "name" = $2 WHERE "id" = $1
            RETURNING "id" AS "id: CategoryId", "name", "created_at"
            "#,
            self.id as CategoryId,
            self.name,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete a category, leaving its torrents uncategorized. Outputs whether
/// there was one.
#[derive(Debug, Clone, Copy)]
pub struct DeleteCategory {
    pub id: CategoryId,
}

impl Query for DeleteCategory {
    // The delete clears `category_id` of the category's torrents.
    type Effect = (Write<CategoryEntity>, Write<super::torrent::TorrentEntity>);
}

impl Execute<PgSource> for DeleteCategory {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "torrent"."category" WHERE "id" = $1"#,
            self.id as CategoryId,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
