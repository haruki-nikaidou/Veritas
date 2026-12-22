//! The `torrent.table_layout` table: how the torrent list shows for each
//! member who saved a layout.

use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use sqlx::types::Json;
use std::collections::BTreeMap;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// Widths in CSS pixels, by column key.
pub type Widths = BTreeMap<String, u32>;

/// A row of `torrent.table_layout`.
#[derive(Debug, Clone)]
pub struct TableLayoutEntity {
    pub member_id: MemberId,
    /// The column keys shown, in order.
    pub columns: Vec<String>,
    pub widths: Json<Widths>,
}

impl Entity for TableLayoutEntity {}

/// The layout a member saved; `None` when there is none.
#[derive(Debug, Clone, Copy)]
pub struct GetTableLayout {
    pub member_id: MemberId,
}

impl Query for GetTableLayout {
    type Effect = Read<TableLayoutEntity>;
}

impl Execute<PgSource> for GetTableLayout {
    type Output = Option<TableLayoutEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:GetTableLayout", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TableLayoutEntity,
            r#"
            SELECT "member_id" AS "member_id: MemberId", "columns",
                   "widths" AS "widths: Json<Widths>"
            FROM "torrent"."table_layout" WHERE "member_id" = $1
            "#,
            self.member_id as MemberId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Store a member's layout, replacing the one saved before. An unknown
/// member is a foreign-key violation.
#[derive(Debug, Clone)]
pub struct UpsertTableLayout {
    pub member_id: MemberId,
    pub columns: Vec<String>,
    pub widths: Widths,
}

impl Query for UpsertTableLayout {
    type Effect = Write<TableLayoutEntity>;
}

impl Execute<PgSource> for UpsertTableLayout {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertTableLayout", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"
            INSERT INTO "torrent"."table_layout" ("member_id", "columns", "widths") VALUES ($1, $2, $3)
            ON CONFLICT ("member_id") DO UPDATE SET "columns" = $2, "widths" = $3
            "#,
            self.member_id as MemberId,
            &self.columns,
            Json(self.widths) as Json<Widths>,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}
