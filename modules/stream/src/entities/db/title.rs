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

/// The format of a cover, stored as its MIME type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverType {
    Jpeg,
    Png,
    Webp,
}

impl CoverType {
    /// The format of MIME type `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Jpeg, Self::Png, Self::Webp]
            .into_iter()
            .find(|format| format.as_str() == name)
    }

    /// The MIME type.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

/// Whether a title is linked to a metadata provider's entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatchState {
    /// The matching job has yet to look for it.
    Pending,
    /// Linked; `stream.title_source` has its row.
    Matched,
    /// The job found no certain match.
    Unmatched,
    /// A manager said there is none; the job leaves it alone.
    Manual,
}

/// What happens to a title's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MatchEvent {
    /// The job found its entry.
    Found,
    /// The job found no certain match.
    Missed,
    /// It is linked by hand.
    Link,
    /// Its link is removed, or a manager says there is none.
    Unlink,
    /// The job is to look again.
    Requeue,
}

impl MatchState {
    const ALL: [Self; 4] = [Self::Pending, Self::Matched, Self::Unmatched, Self::Manual];

    /// The state named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.as_str() == name)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Matched => "matched",
            Self::Unmatched => "unmatched",
            Self::Manual => "manual",
        }
    }

    /// The state `event` leads to; `None` when it cannot happen here.
    pub const fn after(self, event: MatchEvent) -> Option<Self> {
        match (self, event) {
            (Self::Pending, MatchEvent::Found) => Some(Self::Matched),
            (Self::Pending, MatchEvent::Missed) => Some(Self::Unmatched),
            (_, MatchEvent::Found | MatchEvent::Missed) => None,
            (_, MatchEvent::Link) => Some(Self::Matched),
            (_, MatchEvent::Unlink) => Some(Self::Manual),
            (Self::Unmatched | Self::Manual, MatchEvent::Requeue) => Some(Self::Pending),
            (Self::Pending | Self::Matched, MatchEvent::Requeue) => None,
        }
    }
}

text_enum!(CoverType, "title cover type");
text_enum!(MatchState, "title match state");

/// A row of `stream.title`. No two titles' names are equal ignoring case.
/// `cover_id` and `cover_type` are both set or both `None`.
#[derive(Debug, Clone)]
pub struct TitleEntity {
    pub id: TitleId,
    /// 1 to 200 characters.
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// Empty when unknown; at most 200 characters.
    pub original_name: String,
    /// Empty when unknown; at most 5000 characters.
    pub synopsis: String,
    /// 1870 to 2200; `None` when unknown.
    pub year: Option<i32>,
    /// Empty for none; at most 40 characters.
    pub category: String,
    /// At most 30.
    pub tags: Vec<String>,
    /// The object `covers/<cover_id>` of the platform bucket.
    pub cover_id: Option<Uuid>,
    pub cover_type: Option<CoverType>,
    pub match_state: MatchState,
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
               RETURNING "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState""#,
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
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" WHERE "id" = $1"#,
            self.id as TitleId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// The title whose cover is `cover`.
#[derive(Debug, Clone, Copy)]
pub struct FindTitleByCover {
    pub cover: Uuid,
}

impl Query for FindTitleByCover {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for FindTitleByCover {
    type Output = Option<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindTitleByCover", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" WHERE "cover_id" = $1"#,
            self.cover,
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
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" ORDER BY lower("name")"#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles among `ids`, in no order.
#[derive(Debug, Clone)]
pub struct ListTitlesByIds {
    pub ids: Vec<TitleId>,
}

impl Query for ListTitlesByIds {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for ListTitlesByIds {
    type Output = Vec<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListTitlesByIds", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let ids: Vec<Uuid> = self.ids.into_iter().map(|id| id.0).collect();
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" WHERE "id" = ANY($1)"#,
            &ids,
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles the matching job has yet to look for, the oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListPendingTitles {
    pub limit: i64,
}

impl Query for ListPendingTitles {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for ListPendingTitles {
    type Output = Vec<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListPendingTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" WHERE "match_state" = 'pending' ORDER BY "created_at" LIMIT $1"#,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles without a match that could have one: pending and unmatched,
/// the oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListWaitingTitles;

impl Query for ListWaitingTitles {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for ListWaitingTitles {
    type Output = Vec<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListWaitingTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"SELECT "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState"
               FROM "stream"."title" WHERE "match_state" IN ('pending', 'unmatched')
               ORDER BY "created_at""#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles whose name, original name, category, a tag or an alias of
/// their provider's matches the `ILIKE` pattern `pattern`: those whose name
/// matches `prefix` first, then by name.
#[derive(Debug, Clone)]
pub struct SearchTitles {
    pub pattern: String,
    pub prefix: String,
    pub limit: i64,
}

impl Query for SearchTitles {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for SearchTitles {
    type Output = Vec<TitleId>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SearchTitles", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_scalar!(
            "sql/search_titles.sql",
            self.pattern,
            self.prefix,
            self.limit
        )
        .fetch_all(conn)
        .await
    }
}

/// The titles that can be watched, the one whose video became ready last
/// first.
#[derive(Debug, Clone, Copy)]
pub struct ListJustAdded {
    pub limit: i64,
}

impl Query for ListJustAdded {
    type Effect = Read<TitleEntity>;
}

impl Execute<PgSource> for ListJustAdded {
    type Output = Vec<TitleId>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListJustAdded", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_scalar!("sql/list_just_added.sql", self.limit)
            .fetch_all(conn)
            .await
    }
}

/// Replace what a manager may write of title `id`; `None` without it. A
/// name taken in another case is a unique violation of `title_name`.
#[derive(Debug, Clone)]
pub struct UpdateTitle {
    pub id: TitleId,
    pub name: String,
    pub original_name: String,
    pub synopsis: String,
    pub year: Option<i32>,
    pub category: String,
    pub tags: Vec<String>,
}

impl Query for UpdateTitle {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for UpdateTitle {
    type Output = Option<TitleEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateTitle", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            TitleEntity,
            r#"UPDATE "stream"."title" SET "name" = $2, "original_name" = $3, "synopsis" = $4,
                   "year" = $5, "category" = $6, "tags" = $7
               WHERE "id" = $1
               RETURNING "id" AS "id: TitleId", "name", "created_at", "original_name", "synopsis",
                   "year", "category", "tags", "cover_id", "cover_type" AS "cover_type: CoverType",
                   "match_state" AS "match_state: MatchState""#,
            self.id as TitleId,
            self.name,
            self.original_name,
            self.synopsis,
            self.year,
            self.category,
            &self.tags,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set what a provider knows of title `id`; whether it exists.
#[derive(Debug, Clone)]
pub struct SetTitleFacts {
    pub id: TitleId,
    pub original_name: String,
    pub synopsis: String,
    pub year: Option<i32>,
}

impl Query for SetTitleFacts {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for SetTitleFacts {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetTitleFacts", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."title" SET "original_name" = $2, "synopsis" = $3, "year" = $4
               WHERE "id" = $1"#,
            self.id as TitleId,
            self.original_name,
            self.synopsis,
            self.year,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Set or remove the cover of title `id`; whether the title exists.
#[derive(Debug, Clone, Copy)]
pub struct SetTitleCover {
    pub id: TitleId,
    pub cover: Option<(Uuid, CoverType)>,
}

impl Query for SetTitleCover {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for SetTitleCover {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetTitleCover", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let (cover, format) = self.cover.unzip();
        let done = sqlx::query!(
            r#"UPDATE "stream"."title" SET "cover_id" = $2, "cover_type" = $3 WHERE "id" = $1"#,
            self.id as TitleId,
            cover,
            format as Option<CoverType>,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}

/// Move title `id` from match state `from` to `to`; `false` when it is in
/// another.
#[derive(Debug, Clone, Copy)]
pub struct SetMatchState {
    pub id: TitleId,
    pub from: MatchState,
    pub to: MatchState,
}

impl Query for SetMatchState {
    type Effect = Write<TitleEntity>;
}

impl Execute<PgSource> for SetMatchState {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:SetMatchState", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"UPDATE "stream"."title" SET "match_state" = $3 WHERE "id" = $1 AND "match_state" = $2"#,
            self.id as TitleId,
            self.from as MatchState,
            self.to as MatchState,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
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

#[cfg(test)]
mod tests {
    use super::MatchEvent::{Found, Link, Missed, Requeue, Unlink};
    use super::MatchState::{Manual, Matched, Pending, Unmatched};

    #[test]
    fn a_link_by_hand_wins_and_the_job_only_moves_pending_titles() {
        let table = [
            (
                Pending,
                [
                    Some(Matched),
                    Some(Unmatched),
                    Some(Matched),
                    Some(Manual),
                    None,
                ],
            ),
            (
                Unmatched,
                [None, None, Some(Matched), Some(Manual), Some(Pending)],
            ),
            (Matched, [None, None, Some(Matched), Some(Manual), None]),
            (
                Manual,
                [None, None, Some(Matched), Some(Manual), Some(Pending)],
            ),
        ];
        for (state, expected) in table {
            let got = [Found, Missed, Link, Unlink, Requeue].map(|event| state.after(event));
            assert_eq!(got, expected, "{state:?}");
        }
    }
}
