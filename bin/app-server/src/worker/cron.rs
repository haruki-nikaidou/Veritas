//! The cron worker: runs each module's `CronJob`s in this process.
//!
//! Every replica in a cron mode runs every job, so jobs are idempotent or
//! take a Redis lock themselves.

use super::Services;
use ai_agent::hooks::usage::DeleteOldUsageReceipts;
use ai_background_task::hooks::expired::RequeueExpiredTasks;
use ai_background_task::services::task::TaskService;
use auth::hooks::session_expiry::ExpireSessionsJob;
use auth::services::session::SessionService;
use base::entities::redis::RedisDb;
use base::events::Publisher;
use base::hooks::audit::DeleteOldAuditRecords;
use base::services::config::ConfigLoader;
use bookkeeping::hooks::investment::RecordDuePayouts;
use bookkeeping::hooks::recurring::RecordDuePayments;
use bookkeeping::services::investment::InvestmentService;
use bookkeeping::services::recurring::RecurringService;
use connection::hooks::signing_key::RotateSigningKeysJob;
use connection::hooks::token::ExpireTokenGrantsJob;
use connection::hooks::webhook::{DeleteOldWebhookDeliveriesJob, DispatchWebhooksJob};
use connection::services::signing_key::SigningKeyService;
use connection::services::token::TokenService;
use connection::services::webhook::WebhookService;
use mailer::hooks::mail_retention::DeleteOldMailContent;
use mailer::hooks::stale_mail::FailStaleMail;
use membership::hooks::expiry::{AnnounceExpiringWindows, ExpireWindows};
use membership::hooks::join_request::ExpireJoinRequestsJob;
use membership::hooks::purge::{PurgeDeletedSubjects, PurgeUnenrolledMembers};
use membership::services::authz_cache::MembershipDb;
use notification::hooks::inbox_retention::DeleteOldInboxItems;
use notification::hooks::retention::DeleteOldDeliveryMessages;
use service_storage::hooks::stale_uploads::ReleaseStaleUploads;
use service_storage::services::bucket::Bucket;
use stream::hooks::expired::RequeueExpiredSubmissions;
use stream::hooks::lost_receives::FailLostReceives;
use stream::hooks::metadata::{MatchPendingTitles, RefreshAnidbTitlesJob};
use stream::services::metadata::MetadataService;
use stream::services::submission::SubmissionService;
use torrent::hooks::lost_copies::FailLostCopies;
use torrent::services::copy::CopyService;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::services::cron_job::CronRuntime;

/// Start every job. Must be called within the Tokio runtime.
pub fn start(services: &Services) -> CronRuntime {
    let (_, runtime) = services
        .clone()
        // ai_agent
        .compose_cron_job(|s| {
            DeleteOldUsageReceipts::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone())
        })
        // ai_background_task
        .compose_cron_job(|s| RequeueExpiredTasks::new(s.provide::<TaskService, _>().clone()))
        // auth
        .compose_cron_job(|s| ExpireSessionsJob::new(s.provide::<SessionService, _>().clone()))
        // base
        .compose_cron_job(|s| {
            DeleteOldAuditRecords::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
            )
        })
        // bookkeeping
        .compose_cron_job(|s| RecordDuePayments::new(s.provide::<RecurringService, _>().clone()))
        .compose_cron_job(|s| RecordDuePayouts::new(s.provide::<InvestmentService, _>().clone()))
        // connection
        .compose_cron_job(|s| {
            RotateSigningKeysJob::new(
                s.provide::<SigningKeyService, _>().clone(),
                s.provide::<RedisDb<ReadWrite>, _>().clone(),
            )
        })
        .compose_cron_job(|s| ExpireTokenGrantsJob::new(s.provide::<TokenService, _>().clone()))
        .compose_cron_job(|s| DispatchWebhooksJob::new(s.provide::<WebhookService, _>().clone()))
        .compose_cron_job(|s| {
            DeleteOldWebhookDeliveriesJob::new(s.provide::<WebhookService, _>().clone())
        })
        // mailer
        .compose_cron_job(|s| {
            DeleteOldMailContent::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            FailStaleMail::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
            )
        })
        // membership
        .compose_cron_job(|s| {
            ExpireWindows::new(
                s.provide::<MembershipDb, _>().clone(),
                s.provide::<RedisDb<ReadWrite>, _>().clone(),
                s.provide::<Publisher, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            AnnounceExpiringWindows::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<RedisDb<ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
                s.provide::<Publisher, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            PurgeDeletedSubjects::new(
                s.provide::<MembershipDb, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
                s.provide::<Publisher, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            PurgeUnenrolledMembers::new(
                s.provide::<MembershipDb, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
                s.provide::<Publisher, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            ExpireJoinRequestsJob::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
                s.provide::<Publisher, _>().clone(),
            )
        })
        // notification
        .compose_cron_job(|s| {
            DeleteOldDeliveryMessages::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            DeleteOldInboxItems::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<ConfigLoader, _>().clone(),
            )
        })
        // service_storage
        .compose_cron_job(|s| {
            ReleaseStaleUploads::new(
                s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
                s.provide::<Bucket, _>().clone(),
            )
        })
        // stream
        .compose_cron_job(|s| {
            RequeueExpiredSubmissions::new(s.provide::<SubmissionService, _>().clone())
        })
        .compose_cron_job(|s| FailLostReceives::new(s.provide::<SubmissionService, _>().clone()))
        .compose_cron_job(|s| {
            MatchPendingTitles::new(
                s.provide::<MetadataService, _>().clone(),
                s.provide::<RedisDb<ReadWrite>, _>().clone(),
            )
        })
        .compose_cron_job(|s| {
            RefreshAnidbTitlesJob::new(
                s.provide::<MetadataService, _>().clone(),
                s.provide::<RedisDb<ReadWrite>, _>().clone(),
            )
        })
        // torrent
        .compose_cron_job(|s| FailLostCopies::new(s.provide::<CopyService, _>().clone()))
        .start();
    tracing::info!("cron worker started");
    runtime
}
