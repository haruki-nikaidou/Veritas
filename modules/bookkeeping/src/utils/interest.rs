//! Interest rates in percent a year, the simple interest they earn, and
//! the day a notice deposit pays out.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use std::str::FromStr;
use time::{Date, Duration};

/// The most decimal places a percentage keeps (`numeric(9, 6)`).
const PERCENT_SCALE: u32 = 6;
/// The days of the year interest is counted over, whatever the year.
const YEAR_DAYS: i64 = 365;

/// A percentage written as a decimal: 0 to 100, at most 6 decimal places;
/// `InvalidInput` otherwise.
pub fn parse_percent(text: &str) -> Result<Decimal, base::Error> {
    let percent = Decimal::from_str(text.trim()).map_err(|_| base::Error::InvalidInput)?;
    if valid_percent(percent) {
        Ok(percent.normalize())
    } else {
        Err(base::Error::InvalidInput)
    }
}

/// Whether `percent` is one [`parse_percent`] accepts.
pub fn valid_percent(percent: Decimal) -> bool {
    percent >= Decimal::ZERO
        && percent <= Decimal::ONE_HUNDRED
        && percent.normalize().scale() <= PERCENT_SCALE
}

/// The simple interest `principal` minor units earn at `rate` percent a
/// year from `from` to `to`, counting 365 days a year, rounded down. 0
/// when `to` is not after `from` or the principal is not positive; `None`
/// out of range.
pub fn simple_interest(principal: i64, rate: Decimal, from: Date, to: Date) -> Option<i64> {
    let days = i64::from(to.to_julian_day()).checked_sub(i64::from(from.to_julian_day()))?;
    if days <= 0 || principal <= 0 {
        return Some(0);
    }
    Decimal::from(principal)
        .checked_mul(rate)?
        .checked_mul(Decimal::from(days))?
        .checked_div(Decimal::from(YEAR_DAYS.checked_mul(100)?))?
        .floor()
        .to_i64()
}

/// The day a notice given on `notice_on` pays out: `notice_days` later, and
/// not before `min_hold_days` after `opened_on`. `None` out of range.
pub fn withdrawal_day(
    notice_on: Date,
    notice_days: i16,
    opened_on: Date,
    min_hold_days: i16,
) -> Option<Date> {
    let noticed = notice_on.checked_add(Duration::days(i64::from(notice_days)))?;
    let held = opened_on.checked_add(Duration::days(i64::from(min_hold_days)))?;
    Some(noticed.max(held))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::date::parse_date;

    fn day(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    fn percent(text: &str) -> Decimal {
        Decimal::from_str(text).unwrap()
    }

    #[test]
    fn a_year_at_one_percent() {
        // 1,000,000 at 1% for 365 days.
        assert_eq!(
            simple_interest(
                1_000_000,
                percent("1"),
                day("2026-04-01"),
                day("2027-04-01")
            ),
            Some(10_000)
        );
    }

    #[test]
    fn rounds_down_to_the_minor_unit() {
        // 100,000 at 0.25% for 30 days is 20.54...
        assert_eq!(
            simple_interest(
                100_000,
                percent("0.25"),
                day("2026-01-01"),
                day("2026-01-31")
            ),
            Some(20)
        );
        // 1 minor unit never earns a whole one in a week.
        assert_eq!(
            simple_interest(1, percent("5"), day("2026-01-01"), day("2026-01-08")),
            Some(0)
        );
    }

    #[test]
    fn a_leap_year_counts_its_366_days_over_365() {
        assert_eq!(
            simple_interest(365_000, percent("1"), day("2024-01-01"), day("2025-01-01")),
            Some(3_660)
        );
    }

    #[test]
    fn nothing_before_it_opens_or_without_principal() {
        let rate = percent("3");
        assert_eq!(
            simple_interest(1_000, rate, day("2026-02-01"), day("2026-02-01")),
            Some(0)
        );
        assert_eq!(
            simple_interest(1_000, rate, day("2026-02-01"), day("2026-01-01")),
            Some(0)
        );
        assert_eq!(
            simple_interest(-1_000, rate, day("2026-01-01"), day("2027-01-01")),
            Some(0)
        );
        assert_eq!(
            simple_interest(1_000, Decimal::ZERO, day("2026-01-01"), day("2027-01-01")),
            Some(0)
        );
    }

    #[test]
    fn out_of_range_is_none() {
        assert_eq!(
            simple_interest(
                i64::MAX,
                percent("100"),
                day("0001-01-01"),
                day("9999-12-31")
            ),
            None
        );
    }

    #[test]
    fn percentages_are_bounded() {
        assert_eq!(parse_percent(" 0.250 ").unwrap(), percent("0.25"));
        assert_eq!(parse_percent("0").unwrap(), Decimal::ZERO);
        assert_eq!(parse_percent("100").unwrap(), Decimal::ONE_HUNDRED);
        for text in ["-0.1", "100.000001", "0.0000001", "abc", ""] {
            assert!(parse_percent(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_notice_waits_for_the_holding_period() {
        // Seven days' holding, two days' notice.
        let opened = day("2026-03-01");
        // Notice on the day it opened: the holding period decides.
        assert_eq!(
            withdrawal_day(opened, 2, opened, 7),
            Some(day("2026-03-08"))
        );
        // Notice once held long enough: the notice days decide.
        assert_eq!(
            withdrawal_day(day("2026-03-20"), 2, opened, 7),
            Some(day("2026-03-22"))
        );
        // The two meet.
        assert_eq!(
            withdrawal_day(day("2026-03-06"), 2, opened, 7),
            Some(day("2026-03-08"))
        );
    }
}
