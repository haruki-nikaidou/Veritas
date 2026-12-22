//! The `stream.title` table: the works in the library.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// The ID of a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct TitleId(pub Uuid);

impl TitleId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// A row of `stream.title`. No two titles' names are equal ignoring case.
#[derive(Debug, Clone)]
pub struct TitleEntity {
    pub id: TitleId,
    /// 1 to 200 characters.
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for TitleEntity {}

/// Add a title. A name taken in another case is a unique violation of
/// `title_name`.
#[derive(Debug, Clone)]
pub struct InsertTitle {
    pub id: TitleId,
    pub name: String,
}

impl Query for InsertTitle {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for InsertTitle {
    type Output = TitleEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"INSERT INTO "stream"."title" ("id", "name") VALUES ($1, $2)
               RETURNING "id" AS "id: TitleId", "name", "created_at""#,
            self.id as TitleId,
            self.name,
        )
        .fetch_one(conn)
        .await
    }
}

/// Title `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindTitle {
    pub id: TitleId,
}

impl Query for FindTitle {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for FindTitle {
    type Output = Option<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at"
               FROM "stream"."title" WHERE "id" = $1"#,
            self.id as TitleId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Every title, by name.
#[derive(Debug, Clone, Copy)]
pub struct ListTitles;

impl Query for ListTitles {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for ListTitles {
    type Output = Vec<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at"
               FROM "stream"."title" ORDER BY lower("name")"#,
        )
        .fetch_all(conn)
        .await
    }
}

/// Rename title `id`; `None` without it.
#[derive(Debug, Clone)]
pub struct RenameTitle {
    pub id: TitleId,
    pub name: String,
}

impl Query for RenameTitle {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for RenameTitle {
    type Output = Option<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RenameTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"UPDATE "stream"."title" SET "name" = $2 WHERE "id" = $1
               RETURNING "id" AS "id: TitleId", "name", "created_at""#,
            self.id as TitleId,
            self.name,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete title `id` with its episodes, their submissions and subtitles;
/// whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteTitle {
    pub id: TitleId,
}

impl Query for DeleteTitle {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for DeleteTitle {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "stream"."title" WHERE "id" = $1"#,
            self.id as TitleId,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
