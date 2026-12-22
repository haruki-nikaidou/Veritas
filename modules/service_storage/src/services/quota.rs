//! `QuotaService`: storage limits and usage.
//!
//! A limit covers everything every service keeps for a member: its own
//! (`service_storage.member_quota`) or else the default
//! (`@service_storage/quota`). Usage is `service_storage.member_usage`.

use crate::config::QuotaConfig;
use crate::entities::db::quota::{DeleteMemberQuota, FindMemberQuota, UpsertMemberQuota};
use crate::entities::db::usage::{
    FindMemberUsage, ListMemberUsage as ListMemberUsageRows, SumUsageByScope,
};
use crate::error::Error;
use crate::services::{ManageGuard, OwnUsageGuard, now_utc};
use base::services::config::{ConfigLoader, ConfigUpdater, LoadConfig, UpdateConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::{FindMemberNames, FindSignInMember, MembershipQueryService};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Reads usage, and reads and sets limits.
#[derive(Clone)]
pub struct QuotaService {
    db: Db<PgSource, ReadWrite>,
    config: ConfigLoader,
    updater: ConfigUpdater,
    directory: MembershipQueryService,
}

impl QuotaService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        config: ConfigLoader,
        updater: ConfigUpdater,
        directory: MembershipQueryService,
    ) -> Self {
        Self {
            db,
            config,
            updater,
            directory,
        }
    }

    async fn default_limit(&self) -> Result<u64, Error> {
        Ok(self
            .config
            .process(LoadConfig::<QuotaConfig>::new())
            .await?
            .default_limit_bytes)
    }

    /// `member`'s limit and whether it is its own.
    pub(crate) async fn limit(&self, member: MemberId) -> Result<(u64, bool), Error> {
        match self.db.process(FindMemberQuota { member }).await? {
            Some(row) => Ok((non_negative(row.limit_bytes), true)),
            None => Ok((self.default_limit().await?, false)),
        }
    }

    /// The bytes charged to `member`.
    async fn used(&self, member: MemberId) -> Result<u64, Error> {
        Ok(non_negative(
            self.db.process(FindMemberUsage { member }).await?,
        ))
    }

    /// `member`'s limit and usage, with its names.
    async fn member_usage(&self, member: MemberId) -> Result<MemberUsageView, Error> {
        let (limit_bytes, limit_overridden) = self.limit(member).await?;
        let used_bytes = self.used(member).await?;
        let names = self.directory.process(FindMemberNames { member }).await?;
        Ok(MemberUsageView {
            member,
            username: names.as_ref().and_then(|names| names.username.clone()),
            display_name: names.and_then(|names| names.display_name),
            limit_bytes,
            limit_overridden,
            used_bytes,
        })
    }
}

/// A count the tables keep non-negative.
fn non_negative(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// A limit the tables can store; `InvalidInput` over `i64::MAX`.
fn column(limit: u64) -> Result<i64, Error> {
    i64::try_from(limit).map_err(|_| base::Error::InvalidInput.into())
}

/// What a member keeps in one scope, uploads in flight included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeUsage {
    pub scope: String,
    pub bytes: u64,
    pub objects: u64,
}

/// A member's limit and usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageSummary {
    pub member: MemberId,
    pub limit_bytes: u64,
    /// The member has a limit of its own.
    pub limit_overridden: bool,
    pub used_bytes: u64,
    /// The biggest first.
    pub scopes: Vec<ScopeUsage>,
}

/// The guard's member's limit and usage.
pub struct GetUsageSummary {
    pub guard: OwnUsageGuard,
}

impl Processor<GetUsageSummary> for QuotaService {
    type Output = UsageSummary;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetUsageSummary", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetUsageSummary) -> Result<UsageSummary, Error> {
        let member = input.guard.subject().object.0;
        let (limit_bytes, limit_overridden) = self.limit(member).await?;
        let used_bytes = self.used(member).await?;
        let scopes = self
            .db
            .process(SumUsageByScope { member })
            .await?
            .into_iter()
            .map(|row| ScopeUsage {
                scope: row.scope,
                bytes: non_negative(row.bytes),
                objects: non_negative(row.objects),
            })
            .collect();
        Ok(UsageSummary {
            member,
            limit_bytes,
            limit_overridden,
            used_bytes,
            scopes,
        })
    }
}

/// The default limit, in bytes.
pub struct GetDefaultLimit {
    pub guard: ManageGuard,
}

impl Processor<GetDefaultLimit> for QuotaService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetDefaultLimit", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetDefaultLimit) -> Result<u64, Error> {
        self.default_limit().await
    }
}

/// Replace the default limit. `InvalidInput` over `i64::MAX`.
pub struct SetDefaultLimit {
    pub guard: ManageGuard,
    pub limit_bytes: u64,
}

impl Processor<SetDefaultLimit> for QuotaService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetDefaultLimit", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetDefaultLimit) -> Result<u64, Error> {
        column(input.limit_bytes)?;
        self.updater
            .process(UpdateConfig {
                value: QuotaConfig {
                    default_limit_bytes: input.limit_bytes,
                },
                by: Some(input.guard.subject().caller.clone()),
            })
            .await?;
        Ok(input.limit_bytes)
    }
}

/// A member's limit and usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberUsageView {
    pub member: MemberId,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub limit_bytes: u64,
    pub limit_overridden: bool,
    pub used_bytes: u64,
}

/// The members with a limit of their own or with bytes stored, the biggest
/// first; at most 500.
pub struct ListMemberUsage {
    pub guard: ManageGuard,
}

impl Processor<ListMemberUsage> for QuotaService {
    type Output = Vec<MemberUsageView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListMemberUsage", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListMemberUsage) -> Result<Vec<MemberUsageView>, Error> {
        let rows = self.db.process(ListMemberUsageRows).await?;
        let default = self.default_limit().await?;
        let mut members = Vec::with_capacity(rows.len());
        for row in rows {
            let names = self
                .directory
                .process(FindMemberNames {
                    member: row.member_id,
                })
                .await?;
            members.push(MemberUsageView {
                member: row.member_id,
                username: names.as_ref().and_then(|names| names.username.clone()),
                display_name: names.and_then(|names| names.display_name),
                limit_bytes: row.limit_bytes.map_or(default, non_negative),
                limit_overridden: row.limit_bytes.is_some(),
                used_bytes: non_negative(row.used_bytes),
            });
        }
        Ok(members)
    }
}

/// A member, by ID or by username.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberRef {
    Id(MemberId),
    Username(String),
}

/// Give a member a limit of its own. `NotFound` for an unknown member;
/// `InvalidInput` over `i64::MAX`. A limit below the member's usage only
/// stops new writes.
pub struct SetMemberLimit {
    pub guard: ManageGuard,
    pub member: MemberRef,
    pub limit_bytes: u64,
}

impl Processor<SetMemberLimit> for QuotaService {
    type Output = MemberUsageView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetMemberLimit", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetMemberLimit) -> Result<MemberUsageView, Error> {
        let limit_bytes = column(input.limit_bytes)?;
        let member = match input.member {
            MemberRef::Id(member) => member,
            MemberRef::Username(identifier) => self
                .directory
                .process(FindSignInMember { identifier })
                .await?
                .ok_or(base::Error::NotFound)?,
        };
        self.db
            .process(UpsertMemberQuota {
                member,
                limit_bytes,
                at: now_utc(),
            })
            .await
            .map_err(|error| match &error {
                sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                    base::Error::NotFound.into()
                }
                _ => Error::from(error),
            })?;
        self.member_usage(member).await
    }
}

/// Drop a member's own limit: the default applies again.
pub struct ClearMemberLimit {
    pub guard: ManageGuard,
    pub member: MemberId,
}

impl Processor<ClearMemberLimit> for QuotaService {
    type Output = MemberUsageView;
    type Error = Error;

    #[tracing::instrument(name = "Service:ClearMemberLimit", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ClearMemberLimit) -> Result<MemberUsageView, Error> {
        self.db
            .process(DeleteMemberQuota {
                member: input.member,
            })
            .await?;
        self.member_usage(input.member).await
    }
}

/// What a member may store and has stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowanceView {
    pub limit_bytes: u64,
    pub used_bytes: u64,
}

/// `member`'s allowance. Unguarded: for the services that keep files for
/// members.
pub struct Allowance {
    pub member: MemberId,
}

impl Processor<Allowance> for QuotaService {
    type Output = AllowanceView;
    type Error = Error;

    #[tracing::instrument(name = "Service:Allowance", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Allowance) -> Result<AllowanceView, Error> {
        let (limit_bytes, _) = self.limit(input.member).await?;
        let used_bytes = self.used(input.member).await?;
        Ok(AllowanceView {
            limit_bytes,
            used_bytes,
        })
    }
}
