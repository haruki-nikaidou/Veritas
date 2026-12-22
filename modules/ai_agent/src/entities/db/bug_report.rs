//! The `ai_agent.bug_report` table: what agents reported about Veritas's
//! tools.

use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `ai_agent.bug_report`, without its `edit_key`: only the agent
/// that filed the report is told it, and only the statements read it.
#[derive(Debug, Clone)]
pub struct BugReportEntity {
    pub id: Uuid,
    pub title: String,
    /// Markdown.
    pub body: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for BugReportEntity {}

/// A report without its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportSummary {
    pub id: Uuid,
    pub title: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

/// Store a report, editable with `edit_key`.
#[derive(Debug, Clone)]
pub struct InsertBugReport {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    pub edit_key: Uuid,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for InsertBugReport {
    type Effect = Write<BugReportEntity>;
}

impl Execute<PgSource> for InsertBugReport {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertBugReport", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"INSERT INTO "ai_agent"."bug_report" ("id", "title", "body", "edit_key", "created_at")
               VALUES ($1, $2, $3, $4, $5)"#,
            self.id,
            self.title,
            self.body,
            self.edit_key,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Change the report `edit_key` edits, if it was created after
/// `created_after`; a part that is `None` stays. `None` when there is no
/// such report.
#[derive(Debug, Clone)]
pub struct UpdateBugReport {
    pub edit_key: Uuid,
    pub title: Option<String>,
    pub body: Option<String>,
    /// UTC.
    pub created_after: PrimitiveDateTime,
}

impl Query for UpdateBugReport {
    type Effect = Write<BugReportEntity>;
}

impl Execute<PgSource> for UpdateBugReport {
    type Output = Option<BugReportSummary>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateBugReport", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            BugReportSummary,
            r#"UPDATE "ai_agent"."bug_report"
               SET "title" = COALESCE($2, "title"), "body" = COALESCE($3, "body")
               WHERE "edit_key" = $1 AND "created_at" > $4
               RETURNING "id", "title", "created_at""#,
            self.edit_key,
            self.title,
            self.body,
            self.created_after,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Up to `limit` reports with an ID before `before`, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListBugReports {
    pub before: Uuid,
    pub limit: i64,
}

impl Query for ListBugReports {
    type Effect = Read<BugReportEntity>;
}

impl Execute<PgSource> for ListBugReports {
    type Output = Vec<BugReportSummary>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListBugReports", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            BugReportSummary,
            r#"SELECT "id", "title", "created_at" FROM "ai_agent"."bug_report"
               WHERE "id" < $1 ORDER BY "id" DESC LIMIT $2"#,
            self.before,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}

/// The report `id`.
#[derive(Debug, Clone, Copy)]
pub struct FindBugReport {
    pub id: Uuid,
}

impl Query for FindBugReport {
    type Effect = Read<BugReportEntity>;
}

impl Execute<PgSource> for FindBugReport {
    type Output = Option<BugReportEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindBugReport", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            BugReportEntity,
            r#"SELECT "id", "title", "body", "created_at" FROM "ai_agent"."bug_report"
               WHERE "id" = $1"#,
            self.id,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete the report `id`; whether it existed.
#[derive(Debug, Clone, Copy)]
pub struct DeleteBugReport {
    pub id: Uuid,
}

impl Query for DeleteBugReport {
    type Effect = Write<BugReportEntity>;
}

impl Execute<PgSource> for DeleteBugReport {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteBugReport", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "ai_agent"."bug_report" WHERE "id" = $1"#,
            self.id,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
