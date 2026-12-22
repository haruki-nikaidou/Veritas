//! `StatisticsService`: monthly sums of expenses and incomes.

use crate::entities::db::category::{CategoryId, CategoryKind};
use crate::entities::db::currency::{CurrencyCode, ListCurrencies};
use crate::entities::db::transaction::{SumByMonthCategory, TransactionKind};
use crate::error::Error;
use crate::services::Reach;
use crate::services::account::exponent;
use crate::utils::money::to_base;
use anyhow::anyhow;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use time::Date;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The longest span, in calendar months counted inclusively.
const MAX_MONTHS: i32 = 36;

/// Sums the books.
#[derive(Clone)]
pub struct StatisticsService {
    db: Db<PgSource, ReadWrite>,
}

impl StatisticsService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// One sum: a month's expenses or incomes of one category in one currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Total {
    /// The first day of the month.
    pub month: Date,
    pub kind: CategoryKind,
    /// `None`: uncategorized.
    pub category_id: Option<CategoryId>,
    pub currency: CurrencyCode,
    pub amount: i64,
    /// `amount` in the base currency's minor unit, at today's rate.
    pub base_amount: i64,
}

/// The sums, and the base currency they are converted to (`None` before any
/// currency exists).
#[derive(Debug, Clone)]
pub struct Statistics {
    pub base_currency: Option<CurrencyCode>,
    pub totals: Vec<Total>,
}

/// The calendar months `from` to `to` span, both counted.
fn months_spanned(from: Date, to: Date) -> Option<i32> {
    to.year()
        .checked_sub(from.year())?
        .checked_mul(12)?
        .checked_add(i32::from(u8::from(to.month())))?
        .checked_sub(i32::from(u8::from(from.month())))?
        .checked_add(1)
}

/// Expense and income sums by month, category and currency from `from` to
/// `to` (inclusive), transfers left out: the caller's own books, or with
/// everyone's in reach everyone's or `owner`'s. `InvalidInput`: `owner`
/// without everyone's books in reach, `to` before `from`, or a span over 36
/// months.
pub struct GetStatistics {
    pub reach: Reach,
    pub owner: Option<MemberId>,
    pub from: Date,
    pub to: Date,
}

impl Processor<GetStatistics> for StatisticsService {
    type Output = Statistics;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetStatistics", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: GetStatistics) -> Result<Statistics, Error> {
        let span = months_spanned(input.from, input.to).unwrap_or(i32::MAX);
        if (input.owner.is_some() && !input.reach.is_all())
            || input.to < input.from
            || span > MAX_MONTHS
        {
            return Err(base::Error::InvalidInput.into());
        }
        let owner = if input.reach.is_all() {
            input.owner
        } else {
            input.reach.viewer()
        };
        let sums = self
            .db
            .process(SumByMonthCategory {
                owner,
                from: input.from,
                to: input.to,
            })
            .await?;
        let currencies = self.db.process(ListCurrencies).await?;
        let base = currencies.iter().find(|currency| currency.is_base);
        let mut totals = Vec::with_capacity(sums.len());
        for sum in sums {
            let (Some(base), Some(currency)) = (
                base,
                currencies
                    .iter()
                    .find(|currency| currency.code == sum.currency),
            ) else {
                return Err(
                    base::Error::BusinessPanic(anyhow!("a sum without its currency")).into(),
                );
            };
            let base_amount = to_base(
                sum.total,
                exponent(currency.exponent)?,
                currency.rate,
                exponent(base.exponent)?,
            )
            .ok_or_else(|| base::Error::BusinessPanic(anyhow!("sum out of range")))?;
            let kind = match sum.kind {
                TransactionKind::Income => CategoryKind::Income,
                TransactionKind::Expense | TransactionKind::Transfer => CategoryKind::Expense,
            };
            totals.push(Total {
                month: sum.month,
                kind,
                category_id: sum.category_id,
                currency: sum.currency,
                amount: sum.total,
                base_amount,
            });
        }
        Ok(Statistics {
            base_currency: base.map(|base| base.code.clone()),
            totals,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::date::parse_date;

    #[test]
    fn spans_count_both_ends() {
        let day = |text| parse_date(text).unwrap();
        assert_eq!(
            months_spanned(day("2026-01-31"), day("2026-01-01")),
            Some(1)
        );
        assert_eq!(
            months_spanned(day("2024-01-01"), day("2026-12-31")),
            Some(36)
        );
        assert_eq!(
            months_spanned(day("2023-12-31"), day("2026-12-01")),
            Some(37)
        );
    }
}
