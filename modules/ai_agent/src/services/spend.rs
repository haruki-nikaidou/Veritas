//! `SpendService`: budgets and usage.
//!
//! A budget covers a calendar month in UTC: a member's own
//! (`ai_agent.member_budget`) or else the default (`@ai_agent/budget`).
//! Spending is the sum of the month's rows of `ai_agent.usage_hourly`.

use crate::config::BudgetConfig;
use crate::entities::db::budget::{DeleteMemberBudget, FindMemberBudget, UpsertMemberBudget};
use crate::entities::db::usage::{
    ListHourlyUsage as ListHourlyRows, ListMemberSpend as ListMemberSpendRows, ModelUsageRow,
    SumMonthSpend, SumUsageByModel, UsageHourlyEntity,
};
use crate::error::Error;
use crate::services::{OwnUsageGuard, SpendGuard, now, now_utc};
use crate::utils::period::month_start;
use base::services::config::{ConfigLoader, ConfigUpdater, LoadConfig, UpdateConfig};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::{FindMemberNames, FindSignInMember, MembershipQueryService};
use time::{Duration, PrimitiveDateTime};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The longest span [`ListHourlyUsage`] reads.
const MAX_HOURLY_SPAN: Duration = Duration::days(31);

/// Reads usage, and reads and sets budgets.
#[derive(Clone)]
pub struct SpendService {
    db: Db<PgSource, ReadWrite>,
    config: ConfigLoader,
    updater: ConfigUpdater,
    directory: MembershipQueryService,
}

impl SpendService {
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

    async fn default_budget(&self) -> Result<u64, Error> {
        Ok(self
            .config
            .process(LoadConfig::<BudgetConfig>::new())
            .await?
            .default_monthly_micro_usd)
    }

    /// `member`'s budget and whether it is its own.
    async fn budget(&self, member: MemberId) -> Result<(u64, bool), Error> {
        match self.db.process(FindMemberBudget { member }).await? {
            Some(row) => Ok((non_negative(row.monthly_micro_usd), true)),
            None => Ok((self.default_budget().await?, false)),
        }
    }

    /// What `member` spent since `from`, in nano-USD.
    async fn spent(&self, member: MemberId, from: PrimitiveDateTime) -> Result<u64, Error> {
        let spent = self.db.process(SumMonthSpend { member, from }).await?;
        Ok(non_negative(spent))
    }

    /// `member`'s spending this month, with its names.
    async fn member_spend(&self, member: MemberId) -> Result<MemberSpendView, Error> {
        let (budget_micro_usd, budget_overridden) = self.budget(member).await?;
        let spent_nano_usd = self.spent(member, month_start(now())).await?;
        let names = self.directory.process(FindMemberNames { member }).await?;
        Ok(MemberSpendView {
            member,
            username: names.as_ref().and_then(|names| names.username.clone()),
            display_name: names.and_then(|names| names.display_name),
            budget_micro_usd,
            budget_overridden,
            spent_nano_usd,
        })
    }
}

/// A count the tables keep non-negative.
fn non_negative(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

/// A budget the tables can store; `InvalidInput` over `i64::MAX`.
fn column(budget: u64) -> Result<i64, Error> {
    i64::try_from(budget).map_err(|_| base::Error::InvalidInput.into())
}

/// A member's budget and usage this month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageSummary {
    pub member: MemberId,
    /// The start of the month, UTC.
    pub period_start: PrimitiveDateTime,
    pub budget_micro_usd: u64,
    /// The member has a budget of its own.
    pub budget_overridden: bool,
    pub spent_nano_usd: u64,
    /// The costliest first.
    pub models: Vec<ModelUsageRow>,
}

/// The guard's member's budget and usage this month.
pub struct GetUsageSummary {
    pub guard: OwnUsageGuard,
}

impl Processor<GetUsageSummary> for SpendService {
    type Output = UsageSummary;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetUsageSummary", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetUsageSummary) -> Result<UsageSummary, Error> {
        let member = input.guard.subject().object.0;
        let period_start = month_start(now());
        let (budget_micro_usd, budget_overridden) = self.budget(member).await?;
        let models = self
            .db
            .process(SumUsageByModel {
                member,
                from: period_start,
            })
            .await?;
        let spent_nano_usd = models
            .iter()
            .map(|row| non_negative(row.cost_nano_usd))
            .fold(0_u64, u64::saturating_add);
        Ok(UsageSummary {
            member,
            period_start,
            budget_micro_usd,
            budget_overridden,
            spent_nano_usd,
            models,
        })
    }
}

/// The guard's member's usage rows from `from` (inclusive) to `to`
/// (exclusive), oldest first. `InvalidInput` when `to` is before `from` or
/// over 31 days after it.
pub struct ListHourlyUsage {
    pub guard: OwnUsageGuard,
    pub from: PrimitiveDateTime,
    pub to: PrimitiveDateTime,
}

impl Processor<ListHourlyUsage> for SpendService {
    type Output = Vec<UsageHourlyEntity>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListHourlyUsage", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListHourlyUsage) -> Result<Vec<UsageHourlyEntity>, Error> {
        let beyond = |limit: PrimitiveDateTime| input.to > limit;
        if input.to < input.from || input.from.checked_add(MAX_HOURLY_SPAN).is_none_or(beyond) {
            return Err(base::Error::InvalidInput.into());
        }
        Ok(self
            .db
            .process(ListHourlyRows {
                member: input.guard.subject().object.0,
                from: input.from,
                to: input.to,
            })
            .await?)
    }
}

/// The default monthly budget, in micro-USD.
pub struct GetDefaultBudget {
    pub guard: SpendGuard,
}

impl Processor<GetDefaultBudget> for SpendService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetDefaultBudget", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetDefaultBudget) -> Result<u64, Error> {
        self.default_budget().await
    }
}

/// Replace the default monthly budget. `InvalidInput` over `i64::MAX`.
pub struct SetDefaultBudget {
    pub guard: SpendGuard,
    pub monthly_micro_usd: u64,
}

impl Processor<SetDefaultBudget> for SpendService {
    type Output = u64;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetDefaultBudget", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetDefaultBudget) -> Result<u64, Error> {
        column(input.monthly_micro_usd)?;
        self.updater
            .process(UpdateConfig {
                value: BudgetConfig {
                    default_monthly_micro_usd: input.monthly_micro_usd,
                },
                by: Some(input.guard.subject().caller.clone()),
            })
            .await?;
        Ok(input.monthly_micro_usd)
    }
}

/// A member's budget and spending this month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSpendView {
    pub member: MemberId,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub budget_micro_usd: u64,
    pub budget_overridden: bool,
    pub spent_nano_usd: u64,
}

/// The members with a budget of their own or with usage this month, the
/// biggest spenders first; at most 500.
pub struct ListMemberSpend {
    pub guard: SpendGuard,
}

impl Processor<ListMemberSpend> for SpendService {
    type Output = Vec<MemberSpendView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListMemberSpend", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListMemberSpend) -> Result<Vec<MemberSpendView>, Error> {
        let rows = self
            .db
            .process(ListMemberSpendRows {
                from: month_start(now()),
            })
            .await?;
        let default = self.default_budget().await?;
        let mut members = Vec::with_capacity(rows.len());
        for row in rows {
            let names = self
                .directory
                .process(FindMemberNames {
                    member: row.member_id,
                })
                .await?;
            members.push(MemberSpendView {
                member: row.member_id,
                username: names.as_ref().and_then(|names| names.username.clone()),
                display_name: names.and_then(|names| names.display_name),
                budget_micro_usd: row.monthly_micro_usd.map_or(default, non_negative),
                budget_overridden: row.monthly_micro_usd.is_some(),
                spent_nano_usd: non_negative(row.spent_nano_usd),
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

/// Give a member a budget of its own. `NotFound` for an unknown member;
/// `InvalidInput` over `i64::MAX`.
pub struct SetMemberBudget {
    pub guard: SpendGuard,
    pub member: MemberRef,
    pub monthly_micro_usd: u64,
}

impl Processor<SetMemberBudget> for SpendService {
    type Output = MemberSpendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetMemberBudget", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetMemberBudget) -> Result<MemberSpendView, Error> {
        let monthly_micro_usd = column(input.monthly_micro_usd)?;
        let member = match input.member {
            MemberRef::Id(member) => member,
            MemberRef::Username(identifier) => self
                .directory
                .process(FindSignInMember { identifier })
                .await?
                .ok_or(base::Error::NotFound)?,
        };
        self.db
            .process(UpsertMemberBudget {
                member,
                monthly_micro_usd,
                at: now_utc(),
            })
            .await
            .map_err(|error| match &error {
                sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
                    base::Error::NotFound.into()
                }
                _ => Error::from(error),
            })?;
        self.member_spend(member).await
    }
}

/// Drop a member's own budget: the default applies again.
pub struct ClearMemberBudget {
    pub guard: SpendGuard,
    pub member: MemberId,
}

impl Processor<ClearMemberBudget> for SpendService {
    type Output = MemberSpendView;
    type Error = Error;

    #[tracing::instrument(name = "Service:ClearMemberBudget", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ClearMemberBudget) -> Result<MemberSpendView, Error> {
        self.db
            .process(DeleteMemberBudget {
                member: input.member,
            })
            .await?;
        self.member_spend(input.member).await
    }
}

/// What a member may spend this month and has spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowanceView {
    pub budget_micro_usd: u64,
    pub spent_nano_usd: u64,
}

/// `member`'s allowance this month. Unguarded: for
/// [`AgentService`](crate::services::run::AgentService) and AI
/// applications' services, on behalf of a member they already checked.
pub struct Allowance {
    pub member: MemberId,
}

impl Processor<Allowance> for SpendService {
    type Output = AllowanceView;
    type Error = Error;

    #[tracing::instrument(name = "Service:Allowance", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: Allowance) -> Result<AllowanceView, Error> {
        let (budget_micro_usd, _) = self.budget(input.member).await?;
        let spent_nano_usd = self.spent(input.member, month_start(now())).await?;
        Ok(AllowanceView {
            budget_micro_usd,
            spent_nano_usd,
        })
    }
}
