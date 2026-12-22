//! The arguments and results of the operations; IDs are UUID strings and
//! times RFC 3339 UTC strings.

use crate::entities::db::bug_report::{BugReportEntity, BugReportSummary};
use crate::services::bug_report::FiledBugReport;
use base::ai::rfc3339;
use membership::services::page::Page;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ComplainArgs {
    /// One line naming the tool and what is wrong; at most 200 characters.
    pub title: String,
    /// Markdown, at most 16 000 characters: the call you made, what you
    /// expected, what happened instead, and the exact error.
    pub body: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Filed {
    pub id: String,
    /// Edits this report for an hour; shown only here.
    pub edit_key: String,
}

impl From<FiledBugReport> for Filed {
    fn from(filed: FiledBugReport) -> Self {
        Self {
            id: filed.id.to_string(),
            edit_key: filed.edit_key.to_string(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    /// From `complain`'s result.
    pub edit_key: String,
    /// The new title; left out, it stays.
    pub title: Option<String>,
    /// The whole new body, in Markdown; left out, it stays.
    pub body: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArgs {
    /// How many to list: 50 when left out, at most 200.
    pub limit: Option<u32>,
    /// `next` of the previous page.
    pub after: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReportIdArgs {
    pub id: String,
}

/// A report without its body.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportSummary {
    pub id: String,
    pub title: String,
    pub created_at: String,
}

impl From<BugReportSummary> for ReportSummary {
    fn from(report: BugReportSummary) -> Self {
        Self {
            id: report.id.to_string(),
            title: report.title,
            created_at: rfc3339(report.created_at),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Reports {
    /// Newest first.
    pub reports: Vec<ReportSummary>,
    /// `after` of the next page; null on the last.
    pub next: Option<String>,
}

impl From<Page<BugReportSummary>> for Reports {
    fn from(page: Page<BugReportSummary>) -> Self {
        Self {
            next: page.next.map(|id| id.to_string()),
            reports: page.items.into_iter().map(ReportSummary::from).collect(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Report {
    pub id: String,
    pub title: String,
    /// Markdown.
    pub body: String,
    pub created_at: String,
}

impl From<BugReportEntity> for Report {
    fn from(report: BugReportEntity) -> Self {
        Self {
            id: report.id.to_string(),
            title: report.title,
            body: report.body,
            created_at: rfc3339(report.created_at),
        }
    }
}
