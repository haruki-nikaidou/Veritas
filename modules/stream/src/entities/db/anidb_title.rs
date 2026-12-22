//! The `stream.anidb_title` table: AniDB's daily list of every anime's
//! titles.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// What a title is to its anime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnidbTitleKind {
    /// The one AniDB lists it by.
    Main,
    Official,
    Synonym,
}

impl AnidbTitleKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Official => "official",
            Self::Synonym => "synonym",
        }
    }
}

/// A title of an anime, a row of `stream.anidb_title` without the time it
/// was loaded.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AnidbTitleRow {
    pub aid: i32,
    pub kind: AnidbTitleKind,
    /// AniDB's language tag, such as `ja` or `x-jat`.
    pub language: String,
    pub title: String,
    /// `title` as [`normalize`](crate::utils::metadata::normalize)d.
    pub normalized: String,
}

impl Entity for AnidbTitleRow {}

/// Add `rows`, or mark those there are as loaded `at`. No two of `rows`
/// share a key.
#[derive(Debug)]
pub struct UpsertAnidbTitles {
    pub rows: Vec<AnidbTitleRow>,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpsertAnidbTitles {
    type Effect = Write<AnidbTitleRow>;
}

impl Execute<PgSource> for UpsertAnidbTitles {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertAnidbTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let count = self.rows.len();
        let mut aids = Vec::with_capacity(count);
        let mut kinds = Vec::with_capacity(count);
        let mut languages = Vec::with_capacity(count);
        let mut titles = Vec::with_capacity(count);
        let mut normalized = Vec::with_capacity(count);
        for row in self.rows {
            aids.push(row.aid);
            kinds.push(row.kind.as_str().to_owned());
            languages.push(row.language);
            titles.push(row.title);
            normalized.push(row.normalized);
        }
        sqlx::query_file!(
            "sql/upsert_anidb_titles.sql",
            &aids,
            &kinds,
            &languages,
            &titles,
            &normalized,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Delete the titles last loaded before `before`: the list no longer has
/// them.
#[derive(Debug, Clone, Copy)]
pub struct DeleteStaleAnidbTitles {
    /// UTC.
    pub before: PrimitiveDateTime,
}

impl Query for DeleteStaleAnidbTitles {
    type Effect = Write<AnidbTitleRow>;
}

impl Execute<PgSource> for DeleteStaleAnidbTitles {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteStaleAnidbTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"DELETE FROM "stream"."anidb_title" WHERE "loaded_at" < $1"#,
            self.before,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// The anime with a title that normalizes to `normalized`; at most two,
/// enough to tell one from several.
#[derive(Debug, Clone)]
pub struct FindAnidbExact {
    pub normalized: String,
}

impl Query for FindAnidbExact {
    type Effect = Read<AnidbTitleRow>;
}

impl Execute<PgSource> for FindAnidbExact {
    type Output = Vec<i32>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindAnidbExact", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_scalar!(
            r#"SELECT DISTINCT "aid" FROM "stream"."anidb_title" WHERE "normalized" = $1 LIMIT 2"#,
            self.normalized,
        )
        .fetch_all(conn)
        .await
    }
}

/// An anime a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnidbHit {
    pub aid: i32,
    /// Its main title.
    pub name: String,
    /// A title of it the search matched.
    pub matched: String,
}

/// The anime with a title containing `normalized`, which is not empty, each
/// once: the one with the shortest such title first.
#[derive(Debug, Clone)]
pub struct SearchAnidbTitles {
    pub normalized: String,
    pub limit: i64,
}

impl Query for SearchAnidbTitles {
    type Effect = Read<AnidbTitleRow>;
}

impl Execute<PgSource> for SearchAnidbTitles {
    type Output = Vec<AnidbHit>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SearchAnidbTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            AnidbHit,
            "sql/search_anidb_titles.sql",
            self.normalized,
            self.limit
        )
        .fetch_all(conn)
        .await
    }
}
