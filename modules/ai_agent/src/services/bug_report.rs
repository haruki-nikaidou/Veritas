//! `BugReportService`: what agents report about Veritas's tools.
//!
//! Only an agent files a report ([`FileBugReport`]), through the toolbox
//! [`Bugs`](crate::ai::Bugs); no gRPC method does. The filing agent alone is
//! told the report's edit key, and may edit the report with it for
//! [`EDIT_WINDOW`] ([`EditBugReport`]). Every holder of `ai_agent.use` reads
//! every report; a holder of `ai_agent.manage` deletes them.

use crate::entities::db::bug_report::{
    BugReportEntity, BugReportSummary, DeleteBugReport as DeleteBugReportRow, FindBugReport,
    InsertBugReport, ListBugReports as ListBugReportRows, UpdateBugReport,
};
use crate::error::Error;
use crate::services::{ManageGuard, UseGuard, now_utc};
use kanau::processor::Processor;
use membership::services::page::{Page, PageRequest};
use time::Duration;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// How long after it was filed a report can be edited.
pub const EDIT_WINDOW: Duration = Duration::hours(1);

const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_CHARS: usize = 16_000;

/// Keeps the bug reports of agents.
#[derive(Clone)]
pub struct BugReportService {
    db: Db<PgSource, ReadWrite>,
}

impl BugReportService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// `text` trimmed; `InvalidInput` when that is empty, over `max` characters,
/// or holds a NUL, which PostgreSQL does not store.
fn checked(text: &str, max: usize) -> Result<String, Error> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > max || text.contains('\0') {
        return Err(base::Error::InvalidInput.into());
    }
    Ok(text.to_owned())
}

/// File a report. `InvalidInput` for a title that is not 1 to 200
/// characters or a body that is not 1 to 16 000.
pub struct FileBugReport {
    pub guard: UseGuard,
    pub title: String,
    /// Markdown.
    pub body: String,
}

/// A report just filed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FiledBugReport {
    pub id: Uuid,
    /// What [`EditBugReport`] takes; only in this result.
    pub edit_key: Uuid,
}

impl Processor<FileBugReport> for BugReportService {
    type Output = FiledBugReport;
    type Error = Error;

    #[tracing::instrument(name = "Service:FileBugReport", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: FileBugReport) -> Result<FiledBugReport, Error> {
        let filed = FiledBugReport {
            id: Uuid::now_v7(),
            edit_key: Uuid::new_v4(),
        };
        self.db
            .process(InsertBugReport {
                id: filed.id,
                title: checked(&input.title, MAX_TITLE_CHARS)?,
                body: checked(&input.body, MAX_BODY_CHARS)?,
                edit_key: filed.edit_key,
                at: now_utc(),
            })
            .await?;
        Ok(filed)
    }
}

/// Change the title, the body or both of the report `edit_key` was given
/// for. `NotFound` for an unknown key, a deleted report, or one filed more
/// than [`EDIT_WINDOW`] ago; `InvalidInput` when nothing changes, or for a
/// text [`FileBugReport`] refuses.
pub struct EditBugReport {
    pub guard: UseGuard,
    pub edit_key: Uuid,
    pub title: Option<String>,
    pub body: Option<String>,
}

impl Processor<EditBugReport> for BugReportService {
    type Output = BugReportSummary;
    type Error = Error;

    #[tracing::instrument(name = "Service:EditBugReport", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: EditBugReport) -> Result<BugReportSummary, Error> {
        if input.title.is_none() && input.body.is_none() {
            return Err(base::Error::InvalidInput.into());
        }
        let title = input
            .title
            .map(|title| checked(&title, MAX_TITLE_CHARS))
            .transpose()?;
        let body = input
            .body
            .map(|body| checked(&body, MAX_BODY_CHARS))
            .transpose()?;
        self.db
            .process(UpdateBugReport {
                edit_key: input.edit_key,
                title,
                body,
                created_after: now_utc().saturating_sub(EDIT_WINDOW),
            })
            .await?
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// The reports, newest first, without their bodies.
pub struct ListBugReports {
    pub guard: UseGuard,
    pub page: PageRequest,
}

impl Processor<ListBugReports> for BugReportService {
    type Output = Page<BugReportSummary>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListBugReports", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListBugReports) -> Result<Page<BugReportSummary>, Error> {
        let rows = self
            .db
            .process(ListBugReportRows {
                before: input.page.after.unwrap_or(Uuid::max()),
                limit: input.page.limit(),
            })
            .await?;
        Ok(Page::from_rows(&input.page, rows, |report| report.id))
    }
}

/// The report `id`; `NotFound` when there is none.
pub struct GetBugReport {
    pub guard: UseGuard,
    pub id: Uuid,
}

impl Processor<GetBugReport> for BugReportService {
    type Output = BugReportEntity;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetBugReport", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetBugReport) -> Result<BugReportEntity, Error> {
        self.db
            .process(FindBugReport { id: input.id })
            .await?
            .ok_or_else(|| base::Error::NotFound.into())
    }
}

/// Delete the report `id`; `NotFound` when there is none.
pub struct DeleteBugReport {
    pub guard: ManageGuard,
    pub id: Uuid,
}

impl Processor<DeleteBugReport> for BugReportService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteBugReport", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteBugReport) -> Result<(), Error> {
        if self.db.process(DeleteBugReportRow { id: input.id }).await? {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}
