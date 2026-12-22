//! The `torrent.torrent` table: one row per torrent the agent has reported,
//! with the metadata members gave it.

use super::category::{CategoryEntity, CategoryId};
use crate::model::InfoHash;
use sqlx::PgConnection;
use sqlx::types::Json;
use std::collections::BTreeMap;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// The attributes members give a torrent: free-form names and values.
pub type Attributes = BTreeMap<String, String>;

/// A row of `torrent.torrent`.
#[derive(Debug, Clone)]
pub struct TorrentEntity {
    pub info_hash: InfoHash,
    /// The torrent's name in qBittorrent, as last reported.
    pub name: String,
    /// `None`: no title given. Never empty.
    pub title: Option<String>,
    /// `None`: uncategorized.
    pub category_id: Option<CategoryId>,
    pub attributes: Json<Attributes>,
    /// UTC.
    pub first_seen_at: PrimitiveDateTime,
}

impl Entity for TorrentEntity {}

/// A torrent with the name of its category: what its search document is
/// built from.
#[derive(Debug, Clone)]
pub struct TorrentDocumentRow {
    pub info_hash: InfoHash,
    pub name: String,
    pub title: Option<String>,
    pub category_id: Option<CategoryId>,
    /// The category's name.
    pub category: Option<String>,
    pub attributes: Json<Attributes>,
}

/// Store the torrents `(info_hash, name)` that have no row, and the new name
/// of those that have one under another name. Outputs the info-hashes of
/// the rows it inserted or renamed; metadata is left as it is.
#[derive(Debug, Clone)]
pub struct UpsertTorrents {
    pub rows: Vec<(InfoHash, String)>,
}

impl Query for UpsertTorrents {
    type Effect = Write<TorrentEntity>;
}

impl Execute<PgSource> for UpsertTorrents {
    type Output = Vec<InfoHash>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertTorrents", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        if self.rows.is_empty() {
            return Ok(Vec::new());
        }
        let (hashes, names): (Vec<InfoHash>, Vec<String>) = self.rows.into_iter().unzip();
        sqlx::query_file_scalar!("sql/upsert_torrents.sql", &hashes as &[InfoHash], &names,)
            .fetch_all(conn)
            .await
    }
}

/// Delete the rows of `hashes`. Outputs how many there were.
#[derive(Debug, Clone)]
pub struct DeleteTorrents {
    pub hashes: Vec<InfoHash>,
}

impl Query for DeleteTorrents {
    type Effect = Write<TorrentEntity>;
}

impl Execute<PgSource> for DeleteTorrents {
    type Output = u64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteTorrents", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "torrent"."torrent" WHERE "info_hash" = ANY($1)"#,
            &self.hashes as &[InfoHash],
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected())
    }
}

/// The rows that carry metadata: a title, a category or an attribute.
#[derive(Debug, Clone, Copy)]
pub struct ListTorrentMetadata;

impl Query for ListTorrentMetadata {
    type Effect = Read<TorrentEntity>;
}

impl Execute<PgSource> for ListTorrentMetadata {
    type Output = Vec<TorrentEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTorrentMetadata", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TorrentEntity,
            r#"
            SELECT "info_hash" AS "info_hash: InfoHash", "name", "title",
                   "category_id" AS "category_id: CategoryId",
                   "attributes" AS "attributes: Json<Attributes>", "first_seen_at"
            FROM "torrent"."torrent"
            WHERE "title" IS NOT NULL OR "category_id" IS NOT NULL OR "attributes" <> '{}'
            "#,
        )
        .fetch_all(conn)
        .await
    }
}

/// Replace the metadata of a torrent. Outputs whether it has a row. An
/// unknown category is a foreign-key violation.
#[derive(Debug, Clone)]
pub struct UpdateTorrentMetadata {
    pub info_hash: InfoHash,
    pub title: Option<String>,
    pub category_id: Option<CategoryId>,
    pub attributes: Attributes,
}

impl Query for UpdateTorrentMetadata {
    type Effect = Write<TorrentEntity>;
}

impl Execute<PgSource> for UpdateTorrentMetadata {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateTorrentMetadata", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let updated = sqlx::query!(
            r#"
            UPDATE "torrent"."torrent" SET "title" = $2, "category_id" = $3, "attributes" = $4
            WHERE "info_hash" = $1
            "#,
            self.info_hash as InfoHash,
            self.title,
            self.category_id as Option<CategoryId>,
            Json(self.attributes) as Json<Attributes>,
        )
        .execute(conn)
        .await?;
        Ok(updated.rows_affected() > 0)
    }
}

/// The torrents filed under a category.
#[derive(Debug, Clone, Copy)]
pub struct TorrentsOfCategory {
    pub category_id: CategoryId,
}

impl Query for TorrentsOfCategory {
    type Effect = Read<TorrentEntity>;
}

impl Execute<PgSource> for TorrentsOfCategory {
    type Output = Vec<InfoHash>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:TorrentsOfCategory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_scalar!(
            r#"
            SELECT "info_hash" AS "info_hash: InfoHash"
            FROM "torrent"."torrent" WHERE "category_id" = $1
            "#,
            self.category_id as CategoryId,
        )
        .fetch_all(conn)
        .await
    }
}

/// The torrents of `hashes`, each with its category's name. Hashes without
/// a row are left out.
#[derive(Debug, Clone)]
pub struct LoadTorrentDocuments {
    pub hashes: Vec<InfoHash>,
}

impl Query for LoadTorrentDocuments {
    type Effect = (Read<TorrentEntity>, Read<CategoryEntity>);
}

impl Execute<PgSource> for LoadTorrentDocuments {
    type Output = Vec<TorrentDocumentRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:LoadTorrentDocuments", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            TorrentDocumentRow,
            "sql/load_torrent_documents.sql",
            &self.hashes as &[InfoHash],
        )
        .fetch_all(conn)
        .await
    }
}

/// The torrents whose info-hash comes after `after` (every torrent if
/// `None`), in ascending info-hash order, at most `limit` of them.
#[derive(Debug, Clone)]
pub struct PageTorrentDocuments {
    pub after: Option<InfoHash>,
    pub limit: i64,
}

impl Query for PageTorrentDocuments {
    type Effect = (Read<TorrentEntity>, Read<CategoryEntity>);
}

impl Execute<PgSource> for PageTorrentDocuments {
    type Output = Vec<TorrentDocumentRow>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:PageTorrentDocuments", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            TorrentDocumentRow,
            "sql/page_torrent_documents.sql",
            self.after as Option<InfoHash>,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
