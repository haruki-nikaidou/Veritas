//! When a recurring payment comes due.

pub use crate::entities::db::recurring_payment::IntervalUnit;
use time::{Date, Month};

/// A recurring payment's schedule: due on `start_on`, then every `count`
/// units after it, until `end_on`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    pub unit: IntervalUnit,
    pub count: u16,
    pub start_on: Date,
    pub end_on: Option<Date>,
}

/// `date` moved by `months` months, its day clamped to the length of the
/// month it lands in; `None` out of range.
fn add_months(date: Date, months: i64) -> Option<Date> {
    let index = i64::from(date.year())
        .checked_mul(12)?
        .checked_add(i64::from(u8::from(date.month())))?
        .checked_sub(1)?
        .checked_add(months)?;
    let year = i32::try_from(index.checked_div_euclid(12)?).ok()?;
    let month = u8::try_from(index.checked_rem_euclid(12)?)
        .ok()?
        .checked_add(1)?;
    let month = Month::try_from(month).ok()?;
    let day = date.day().min(month.length(year));
    Date::from_calendar_date(year, month, day).ok()
}

/// `date` moved by `days` days; `None` out of range.
fn add_days(date: Date, days: i64) -> Option<Date> {
    let julian = i64::from(date.to_julian_day()).checked_add(days)?;
    Date::from_julian_day(i32::try_from(julian).ok()?).ok()
}

/// Months from `from`'s month to `to`'s, ignoring the days.
fn months_between(from: Date, to: Date) -> Option<i64> {
    i64::from(to.year())
        .checked_sub(i64::from(from.year()))?
        .checked_mul(12)?
        .checked_add(i64::from(u8::from(to.month())))?
        .checked_sub(i64::from(u8::from(from.month())))
}

impl Schedule {
    /// The `n`th due date, `n` = 0 being `start_on`, counted from `start_on`
    /// so that a clamped day (Jan 31 → Feb 28) does not drift; `None` out
    /// of range. Ignores `end_on`.
    fn nth(&self, n: i64) -> Option<Date> {
        let steps = n.checked_mul(i64::from(self.count))?;
        match self.unit {
            IntervalUnit::Day => add_days(self.start_on, steps),
            IntervalUnit::Week => add_days(self.start_on, steps.checked_mul(7)?),
            IntervalUnit::Month => add_months(self.start_on, steps),
            IntervalUnit::Year => add_months(self.start_on, steps.checked_mul(12)?),
        }
    }

    /// The first due date strictly after `after`: `start_on` when `after` is
    /// before it; `None` past `end_on` or out of range.
    pub fn next_after(&self, after: Date) -> Option<Date> {
        let next = if after < self.start_on {
            self.start_on
        } else {
            let count = i64::from(self.count.max(1));
            // A first guess at most one step short: the `n`th due date is
            // on or before `after` for this `n`.
            let mut n = match self.unit {
                IntervalUnit::Day => i64::from(after.to_julian_day())
                    .checked_sub(i64::from(self.start_on.to_julian_day()))?
                    .checked_div(count)?,
                IntervalUnit::Week => i64::from(after.to_julian_day())
                    .checked_sub(i64::from(self.start_on.to_julian_day()))?
                    .checked_div(count.checked_mul(7)?)?,
                IntervalUnit::Month => months_between(self.start_on, after)?.checked_div(count)?,
                IntervalUnit::Year => {
                    months_between(self.start_on, after)?.checked_div(count.checked_mul(12)?)?
                }
            };
            let mut next = self.nth(n)?;
            let mut steps = 0u8;
            while next <= after {
                steps = steps.checked_add(1)?;
                if steps > 3 {
                    return None;
                }
                n = n.checked_add(1)?;
                next = self.nth(n)?;
            }
            next
        };
        self.end_on.is_none_or(|end| next <= end).then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::date::parse_date;

    fn day(text: &str) -> Date {
        parse_date(text).unwrap()
    }

    fn schedule(unit: IntervalUnit, count: u16, start_on: &str) -> Schedule {
        Schedule {
            unit,
            count,
            start_on: day(start_on),
            end_on: None,
        }
    }

    #[test]
    fn monthly_from_the_31st_clamps_without_drifting() {
        let monthly = schedule(IntervalUnit::Month, 1, "2025-01-31");
        assert_eq!(
            monthly.next_after(day("2025-01-31")),
            Some(day("2025-02-28"))
        );
        assert_eq!(
            monthly.next_after(day("2025-02-28")),
            Some(day("2025-03-31"))
        );
        let leap = schedule(IntervalUnit::Month, 1, "2024-01-31");
        assert_eq!(leap.next_after(day("2024-01-31")), Some(day("2024-02-29")));
    }

    #[test]
    fn yearly_from_a_leap_day() {
        let yearly = schedule(IntervalUnit::Year, 1, "2024-02-29");
        assert_eq!(
            yearly.next_after(day("2024-02-29")),
            Some(day("2025-02-28"))
        );
        assert_eq!(
            yearly.next_after(day("2027-02-28")),
            Some(day("2028-02-29"))
        );
    }

    #[test]
    fn every_two_weeks() {
        let fortnightly = schedule(IntervalUnit::Week, 2, "2026-01-05");
        assert_eq!(
            fortnightly.next_after(day("2026-01-05")),
            Some(day("2026-01-19"))
        );
        assert_eq!(
            fortnightly.next_after(day("2026-01-18")),
            Some(day("2026-01-19"))
        );
        assert_eq!(
            fortnightly.next_after(day("2026-01-19")),
            Some(day("2026-02-02"))
        );
    }

    #[test]
    fn every_three_days_far_ahead() {
        let every_three = schedule(IntervalUnit::Day, 3, "2026-01-01");
        // Day 364 after the start; the due days are multiples of 3.
        assert_eq!(
            every_three.next_after(day("2026-12-31")),
            Some(day("2027-01-02"))
        );
    }

    #[test]
    fn before_the_start_is_the_start() {
        let monthly = schedule(IntervalUnit::Month, 1, "2026-03-15");
        assert_eq!(
            monthly.next_after(day("2020-01-01")),
            Some(day("2026-03-15"))
        );
    }

    #[test]
    fn nothing_past_the_end() {
        let monthly = Schedule {
            end_on: Some(day("2026-02-20")),
            ..schedule(IntervalUnit::Month, 1, "2026-01-15")
        };
        assert_eq!(
            monthly.next_after(day("2026-01-15")),
            Some(day("2026-02-15"))
        );
        assert_eq!(monthly.next_after(day("2026-02-15")), None);
    }
}
