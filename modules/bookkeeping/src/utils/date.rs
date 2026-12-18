//! Calendar days as the wire carries them (`YYYY-MM-DD`), and today in UTC.
//! Written out by hand: the workspace's `time` has no `macros` feature.

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime};

/// The decimal value of ASCII digits; `None` for anything else.
fn number(digits: &[u8]) -> Option<u16> {
    digits.iter().try_fold(0u16, |value, &digit| {
        if !digit.is_ascii_digit() {
            return None;
        }
        value
            .checked_mul(10)?
            .checked_add(u16::from(digit.checked_sub(b'0')?))
    })
}

/// A calendar day written `YYYY-MM-DD`; `InvalidInput` for anything else,
/// including a day the month doesn't have.
pub fn parse_date(text: &str) -> Result<Date, base::Error> {
    let &[y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = text.as_bytes() else {
        return Err(base::Error::InvalidInput);
    };
    let parsed = (|| {
        let year = i32::from(number(&[y1, y2, y3, y4])?);
        let month = Month::try_from(u8::try_from(number(&[m1, m2])?).ok()?).ok()?;
        let day = u8::try_from(number(&[d1, d2])?).ok()?;
        Date::from_calendar_date(year, month, day).ok()
    })();
    parsed.ok_or(base::Error::InvalidInput)
}

/// `date` as `YYYY-MM-DD`.
pub fn format_date(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Now, in UTC.
pub fn now_utc() -> PrimitiveDateTime {
    let now = OffsetDateTime::now_utc();
    PrimitiveDateTime::new(now.date(), now.time())
}

/// Today's calendar day in UTC.
pub fn today_utc() -> Date {
    OffsetDateTime::now_utc().date()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_round_trip() {
        for text in ["2026-01-31", "2024-02-29", "0001-12-01"] {
            assert_eq!(format_date(parse_date(text).unwrap()), text);
        }
    }

    #[test]
    fn malformed_days_are_refused() {
        for text in [
            "2026-1-31",
            "2026-01-32",
            "2025-02-29",
            "2026-13-01",
            "2026/01/01",
            "+026-01-01",
            "2026-01-01 ",
            "",
        ] {
            assert!(parse_date(text).is_err(), "{text}");
        }
    }
}
