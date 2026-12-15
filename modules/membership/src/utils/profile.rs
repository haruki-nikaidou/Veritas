//! The profile rules of the directory that aren't free text: avatar URLs
//! and birthdays, and the age a birthday gives.
//!
//! An avatar URL is proven like the [text rules](crate::utils::text)
//! (`Proven<String, ValidAvatarUrl>`). A birthday depends on the day it is
//! given, so the service checks it with [`is_birthday`].

use std::convert::Infallible;
use time::{Date, Month};
use url::Url;
use wakuwaku::proof::{DeniedReason, PureVerifier, ValidateError};

/// The avatar URL breaks [`is_avatar_url`].
pub static INVALID_AVATAR_URL: DeniedReason = DeniedReason(
    "must be an absolute https URL of at most 2048 bytes, without whitespace or credentials",
);

/// The longest avatar URL, in bytes.
const MAX_AVATAR_URL_LEN: usize = 2048;

/// The earliest birthday the directory takes.
pub const EARLIEST_BIRTHDAY: Date = match Date::from_calendar_date(1900, Month::January, 1) {
    Ok(date) => date,
    Err(_) => Date::MIN,
};

/// An avatar URL: 1–2048 bytes without whitespace or control characters,
/// absolute, `https` (or `http` on `localhost`, `127.0.0.1` or `[::1]`),
/// without a user name or password.
pub fn is_avatar_url(text: &str) -> bool {
    if text.is_empty()
        || text.len() > MAX_AVATAR_URL_LEN
        || text.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let Ok(url) = Url::parse(text) else {
        return false;
    };
    let web = match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")),
        _ => false,
    };
    web && url.username().is_empty() && url.password().is_none()
}

/// Evidence that a string is an avatar URL ([`is_avatar_url`]).
#[derive(Debug)]
pub struct ValidAvatarUrl(());

fn check_avatar_url(text: &str) -> Result<ValidAvatarUrl, ValidateError<Infallible>> {
    if is_avatar_url(text) {
        Ok(ValidAvatarUrl(()))
    } else {
        Err(ValidateError::Deny(INVALID_AVATAR_URL))
    }
}

/// The check for avatar URLs.
pub static VALID_AVATAR_URL: PureVerifier<String, ValidAvatarUrl, str> =
    PureVerifier::new(check_avatar_url);

/// A date written `YYYY-MM-DD` (RFC 3339 `full-date`); `None` for any other
/// text or a day the calendar doesn't have.
pub fn parse_date(text: &str) -> Option<Date> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<u16> {
        let part = text.get(range)?;
        if part.bytes().all(|b| b.is_ascii_digit()) {
            part.parse().ok()
        } else {
            None
        }
    };
    let year = number(0..4)?;
    let month = Month::try_from(u8::try_from(number(5..7)?).ok()?).ok()?;
    let day = u8::try_from(number(8..10)?).ok()?;
    Date::from_calendar_date(i32::from(year), month, day).ok()
}

/// Whether a birthday given on `today` (UTC) is one: from
/// [`EARLIEST_BIRTHDAY`] to `today`.
pub fn is_birthday(birthday: Date, today: Date) -> bool {
    (EARLIEST_BIRTHDAY..=today).contains(&birthday)
}

/// The age in whole years on `today` of someone born on `birthday`; `None`
/// if `today` is before it. Someone born on 29 February turns a year older
/// on 1 March in a common year.
pub fn age_on(birthday: Date, today: Date) -> Option<u16> {
    let years = today.year().saturating_sub(birthday.year());
    let before_birthday =
        (today.month() as u8, today.day()) < (birthday.month() as u8, birthday.day());
    let years = if before_birthday {
        years.saturating_sub(1)
    } else {
        years
    };
    u16::try_from(years).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: Month, day: u8) -> Date {
        Date::from_calendar_date(year, month, day).unwrap()
    }

    #[test]
    fn avatar_urls() {
        for ok in [
            "https://example.com/a.png",
            "https://cdn.example.com/u/1?size=64#x",
            "http://localhost:5173/a.png",
            "http://127.0.0.1/a.png",
            &format!("https://example.com/{}", "a".repeat(2048 - 20)),
        ] {
            assert!(is_avatar_url(ok), "{ok:?}");
        }
        for bad in [
            "",
            "example.com/a.png",
            "/a.png",
            "http://example.com/a.png",
            "javascript:alert(1)",
            "data:image/png;base64,AAAA",
            "ftp://example.com/a.png",
            "https://user:pass@example.com/a.png",
            " https://example.com/a.png",
            "https://example.com/a b.png",
            "https://example.com/a\n.png",
            &format!("https://example.com/{}", "a".repeat(2048 - 19)),
        ] {
            assert!(!is_avatar_url(bad), "{bad:?}");
        }
    }

    #[test]
    fn dates() {
        assert_eq!(
            parse_date("2000-02-29"),
            Some(date(2000, Month::February, 29))
        );
        assert_eq!(parse_date("1900-01-01"), Some(EARLIEST_BIRTHDAY));
        for bad in [
            "",
            "2001-02-29",
            "2000-13-01",
            "2000-00-10",
            "2000-1-01",
            "20000101",
            "+200-01-01",
            "2000-01-01T00:00:00Z",
            "２０００-01-01",
        ] {
            assert_eq!(parse_date(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn birthdays() {
        let today = date(2026, Month::December, 16);
        assert!(is_birthday(EARLIEST_BIRTHDAY, today));
        assert!(is_birthday(today, today));
        assert!(!is_birthday(date(1899, Month::December, 31), today));
        assert!(!is_birthday(date(2026, Month::December, 17), today));
    }

    #[test]
    fn ages() {
        let born = date(2008, Month::December, 16);
        assert_eq!(age_on(born, date(2026, Month::December, 15)), Some(17));
        assert_eq!(age_on(born, date(2026, Month::December, 16)), Some(18));
        assert_eq!(age_on(born, born), Some(0));
        assert_eq!(age_on(born, date(2008, Month::December, 15)), None);
        let leap = date(2008, Month::February, 29);
        assert_eq!(age_on(leap, date(2026, Month::February, 28)), Some(17));
        assert_eq!(age_on(leap, date(2026, Month::March, 1)), Some(18));
        assert_eq!(age_on(leap, date(2028, Month::February, 29)), Some(20));
    }
}
