//! The periods usage is counted in: calendar months and hours, in UTC.

use time::{OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

/// `now` in UTC, as the tables store it.
pub fn utc(now: OffsetDateTime) -> PrimitiveDateTime {
    let now = now.to_offset(UtcOffset::UTC);
    PrimitiveDateTime::new(now.date(), now.time())
}

/// The start of `now`'s calendar month, in UTC.
pub fn month_start(now: OffsetDateTime) -> PrimitiveDateTime {
    let now = utc(now);
    // Day 1 exists in every month.
    let first = now.date().replace_day(1).unwrap_or(now.date());
    PrimitiveDateTime::new(first, Time::MIDNIGHT)
}

/// The start of `now`'s hour, in UTC.
pub fn hour_start(now: OffsetDateTime) -> PrimitiveDateTime {
    let now = utc(now);
    // Minute and second 0 exist in every hour.
    let hour = Time::from_hms(now.hour(), 0, 0).unwrap_or(Time::MIDNIGHT);
    PrimitiveDateTime::new(now.date(), hour)
}

/// [`hour_start`] as Unix seconds.
pub fn hour_start_unix(now: OffsetDateTime) -> i64 {
    hour_start(now).assume_utc().unix_timestamp()
}

/// Unix seconds as a UTC time; `None` out of range.
pub fn from_unix(secs: i64) -> Option<PrimitiveDateTime> {
    OffsetDateTime::from_unix_timestamp(secs).ok().map(utc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn a_month_starts_on_day_one_at_midnight_utc() {
        assert_eq!(
            month_start(datetime!(2026-03-01 00:30 +02:00)),
            datetime!(2026-02-01 00:00)
        );
        assert_eq!(
            month_start(datetime!(2026-12-31 23:59:59.9 UTC)),
            datetime!(2026-12-01 00:00)
        );
    }

    #[test]
    fn an_hour_starts_on_the_hour() {
        let now = datetime!(2026-05-17 14:42:07.5 UTC);
        assert_eq!(hour_start(now), datetime!(2026-05-17 14:00));
        assert_eq!(
            from_unix(hour_start_unix(now)),
            Some(datetime!(2026-05-17 14:00))
        );
        assert_eq!(from_unix(i64::MAX), None);
    }
}
