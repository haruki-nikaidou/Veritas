//! The terms of an investment as a member gives them, and what follows
//! from them: what a payout takes, and the interest estimates.

use crate::entities::db::account::AccountId;
use crate::entities::db::category::CategoryId;
use crate::entities::db::investment::{InvestmentEntity, InvestmentKind, InvestmentTerms};
use crate::utils::interest::{simple_interest, valid_percent};
use rust_decimal::Decimal;
use time::Date;

/// The most days a notice deposit holds or waits (the table's check).
const MAX_DAYS: u32 = 3660;

/// The terms of an investment, as the caller gives them.
#[derive(Debug, Clone)]
pub struct TermsInput {
    /// Percent a year, 0 to 100.
    pub rate: Decimal,
    pub opened_on: Date,
    /// A term deposit's or a bond's maturity; `None` for a notice deposit.
    pub matures_on: Option<Date>,
    pub min_hold_days: u32,
    pub notice_days: u32,
    pub payout_account: Option<AccountId>,
    pub category: Option<CategoryId>,
    pub auto_record: bool,
}

/// `input` as stored for an investment of `kind`; `pending` is the payout
/// date of a notice deposit's pending notice, which the terms keep.
/// `InvalidInput`: a rate out of range; a term deposit or a bond without a
/// maturity after `opened_on`, or with notice days; a notice deposit with
/// a maturity, `auto_record`, days over 3660, or opened after `pending`;
/// `auto_record` without a payout account.
pub(super) fn stored_terms(
    kind: InvestmentKind,
    input: &TermsInput,
    pending: Option<Date>,
) -> Result<InvestmentTerms, base::Error> {
    let invalid = base::Error::InvalidInput;
    if !valid_percent(input.rate) || (input.auto_record && input.payout_account.is_none()) {
        return Err(invalid);
    }
    let payout_on = if kind.on_notice() {
        if input.matures_on.is_some()
            || input.auto_record
            || input.min_hold_days > MAX_DAYS
            || input.notice_days > MAX_DAYS
            || pending.is_some_and(|pending| pending < input.opened_on)
        {
            return Err(invalid);
        }
        pending
    } else {
        match input.matures_on {
            Some(matures_on)
                if matures_on > input.opened_on
                    && input.min_hold_days == 0
                    && input.notice_days == 0 =>
            {
                Some(matures_on)
            }
            _ => return Err(invalid),
        }
    };
    Ok(InvestmentTerms {
        rate: input.rate,
        opened_on: input.opened_on,
        payout_on,
        min_hold_days: i16::try_from(input.min_hold_days).map_err(|_| base::Error::InvalidInput)?,
        notice_days: i16::try_from(input.notice_days).map_err(|_| base::Error::InvalidInput)?,
        payout_account_id: input.payout_account,
        category_id: input.category,
        auto_record: input.auto_record,
    })
}

/// The principal the payout of `terms` takes out of `balance`, and whether
/// that is everything: a notice for less than the balance takes its
/// amount; anything else the whole balance.
pub(super) fn payout_principal(terms: &InvestmentEntity, balance: i64) -> (i64, bool) {
    match terms.payout_amount {
        Some(amount) if amount < balance => (amount, false),
        _ => (balance, true),
    }
}

/// The estimates of an investment holding `balance`: what it has earned
/// until `today`, and what its payout pays. `None` out of range.
pub(super) fn estimates(
    terms: &InvestmentEntity,
    balance: i64,
    today: Date,
) -> Option<(i64, Option<i64>)> {
    if terms.closed_on.is_some() {
        return Some((0, None));
    }
    let until = match terms.payout_on {
        Some(matures_on) if !terms.kind.on_notice() => today.min(matures_on),
        _ => today,
    };
    let accrued = simple_interest(balance, terms.rate, terms.opened_on, until)?;
    let payout = match terms.payout_on {
        Some(payout_on) => {
            let (principal, _) = payout_principal(terms, balance);
            Some(simple_interest(
                principal,
                terms.rate,
                terms.opened_on,
                payout_on,
            )?)
        }
        None => None,
    };
    Some((accrued, payout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::date::{now_utc, parse_date};
    use membership::entities::db::member::MemberId;
    use std::str::FromStr;
    use uuid::Uuid;

    fn day(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    fn input(matures_on: Option<&str>) -> TermsInput {
        TermsInput {
            rate: Decimal::from_str("1").unwrap(),
            opened_on: day("2026-01-01"),
            matures_on: matures_on.map(day),
            min_hold_days: 0,
            notice_days: 0,
            payout_account: None,
            category: None,
            auto_record: false,
        }
    }

    fn entity(kind: InvestmentKind, payout_on: Option<&str>) -> InvestmentEntity {
        InvestmentEntity {
            account_id: AccountId(Uuid::now_v7()),
            owner_id: MemberId(Uuid::now_v7()),
            kind,
            rate: Decimal::from_str("1").unwrap(),
            opened_on: day("2026-01-01"),
            payout_on: payout_on.map(day),
            payout_amount: None,
            min_hold_days: 0,
            notice_days: 0,
            payout_account_id: None,
            category_id: None,
            auto_record: false,
            closed_on: None,
            created_at: now_utc(),
        }
    }

    #[test]
    fn a_term_deposit_needs_a_maturity_after_it_opens() {
        let stored = stored_terms(
            InvestmentKind::TermDeposit,
            &input(Some("2027-01-01")),
            None,
        )
        .unwrap();
        assert_eq!(stored.payout_on, Some(day("2027-01-01")));
        for bad in [None, Some("2026-01-01"), Some("2025-12-31")] {
            assert!(stored_terms(InvestmentKind::Bond, &input(bad), None).is_err());
        }
        let noticed = TermsInput {
            notice_days: 2,
            ..input(Some("2027-01-01"))
        };
        assert!(stored_terms(InvestmentKind::TermDeposit, &noticed, None).is_err());
    }

    #[test]
    fn a_notice_deposit_has_no_maturity_and_keeps_its_notice() {
        let terms = TermsInput {
            min_hold_days: 7,
            notice_days: 2,
            ..input(None)
        };
        let pending = Some(day("2026-03-01"));
        let stored = stored_terms(InvestmentKind::NoticeDeposit, &terms, pending).unwrap();
        assert_eq!(stored.payout_on, pending);
        assert_eq!((stored.min_hold_days, stored.notice_days), (7, 2));
        assert_eq!(
            stored_terms(InvestmentKind::NoticeDeposit, &terms, None)
                .unwrap()
                .payout_on,
            None
        );
        // Opened after the pending withdrawal.
        assert!(
            stored_terms(
                InvestmentKind::NoticeDeposit,
                &terms,
                Some(day("2025-12-31"))
            )
            .is_err()
        );
        assert!(
            stored_terms(
                InvestmentKind::NoticeDeposit,
                &input(Some("2027-01-01")),
                None
            )
            .is_err()
        );
        let long = TermsInput {
            notice_days: 3661,
            ..input(None)
        };
        assert!(stored_terms(InvestmentKind::NoticeDeposit, &long, None).is_err());
    }

    #[test]
    fn automatic_recording_needs_a_payout_account_and_a_maturity() {
        let auto = |payout_account, matures_on| TermsInput {
            auto_record: true,
            payout_account,
            ..input(matures_on)
        };
        let account = Some(AccountId(Uuid::now_v7()));
        assert!(
            stored_terms(
                InvestmentKind::TermDeposit,
                &auto(account, Some("2027-01-01")),
                None
            )
            .is_ok()
        );
        assert!(
            stored_terms(
                InvestmentKind::TermDeposit,
                &auto(None, Some("2027-01-01")),
                None
            )
            .is_err()
        );
        assert!(stored_terms(InvestmentKind::NoticeDeposit, &auto(account, None), None).is_err());
    }

    #[test]
    fn rates_are_percentages() {
        for (rate, ok) in [("0", true), ("100", true), ("100.1", false), ("-1", false)] {
            let terms = TermsInput {
                rate: Decimal::from_str(rate).unwrap(),
                ..input(Some("2027-01-01"))
            };
            assert_eq!(
                stored_terms(InvestmentKind::TermDeposit, &terms, None).is_ok(),
                ok,
                "{rate}"
            );
        }
    }

    #[test]
    fn a_notice_for_less_than_the_balance_is_partial() {
        let mut terms = entity(InvestmentKind::NoticeDeposit, Some("2026-03-01"));
        assert_eq!(payout_principal(&terms, 1_000), (1_000, true));
        terms.payout_amount = Some(400);
        assert_eq!(payout_principal(&terms, 1_000), (400, false));
        // The balance fell to the notice's amount, or below it.
        assert_eq!(payout_principal(&terms, 400), (400, true));
        assert_eq!(payout_principal(&terms, 300), (300, true));
    }

    #[test]
    fn a_term_deposit_earns_until_its_maturity() {
        // 1,000,000 at 1% from 2026-01-01, maturing a year later.
        let terms = entity(InvestmentKind::TermDeposit, Some("2027-01-01"));
        assert_eq!(
            estimates(&terms, 1_000_000, day("2026-01-01")),
            Some((0, Some(10_000)))
        );
        // 73 days in: a fifth of the year.
        assert_eq!(
            estimates(&terms, 1_000_000, day("2026-03-15")),
            Some((2_000, Some(10_000)))
        );
        // Past its maturity it earns no more.
        assert_eq!(
            estimates(&terms, 1_000_000, day("2028-01-01")),
            Some((10_000, Some(10_000)))
        );
    }

    #[test]
    fn a_notice_deposit_earns_until_today_and_pays_what_its_notice_takes() {
        let mut terms = entity(InvestmentKind::NoticeDeposit, None);
        assert_eq!(
            estimates(&terms, 1_000_000, day("2026-03-15")),
            Some((2_000, None))
        );
        // A notice for half of it, paid 73 days after it opened.
        terms.payout_on = Some(day("2026-03-15"));
        terms.payout_amount = Some(500_000);
        assert_eq!(
            estimates(&terms, 1_000_000, day("2026-12-31")),
            Some((9_972, Some(1_000)))
        );
    }

    #[test]
    fn a_closed_investment_earns_nothing() {
        let mut terms = entity(InvestmentKind::TermDeposit, Some("2027-01-01"));
        terms.closed_on = Some(day("2027-01-01"));
        assert_eq!(estimates(&terms, 0, day("2027-06-01")), Some((0, None)));
    }
}
