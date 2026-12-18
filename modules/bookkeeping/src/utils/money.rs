//! Amounts in minor units, rates, and their conversions.

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use std::str::FromStr;

/// The most decimal places a rate keeps (`numeric(24, 12)`).
const RATE_SCALE: u32 = 12;
/// Rates stay below 10^12 (`numeric(24, 12)`).
const RATE_LIMIT: i64 = 1_000_000_000_000;

/// `amount` minor units of a currency with `exponent` decimal places, worth
/// `rate` base-currency units each, in the base currency's minor unit
/// (`base_exponent` places), rounded half away from zero; `None` out of
/// range.
pub fn to_base(amount: i64, exponent: u8, rate: Decimal, base_exponent: u8) -> Option<i64> {
    let value = Decimal::try_new(amount, u32::from(exponent)).ok()?;
    let unit = Decimal::from(10i64.checked_pow(u32::from(base_exponent))?);
    value
        .checked_mul(rate)?
        .checked_mul(unit)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
}

/// A rate written as a decimal: positive, at most 12 decimal places and
/// below 10^12; `InvalidInput` otherwise.
pub fn parse_rate(text: &str) -> Result<Decimal, base::Error> {
    let rate = Decimal::from_str(text.trim()).map_err(|_| base::Error::InvalidInput)?;
    let valid =
        rate > Decimal::ZERO && rate.scale() <= RATE_SCALE && rate < Decimal::from(RATE_LIMIT);
    if valid {
        Ok(rate.normalize())
    } else {
        Err(base::Error::InvalidInput)
    }
}

/// `amount` minor units with `exponent` decimal places, as a decimal
/// string: `-12.34`, or `1000` for exponent 0.
pub fn format_amount(amount: i64, exponent: u8) -> String {
    Decimal::try_new(amount, u32::from(exponent))
        .map_or_else(|_| amount.to_string(), |value| value.to_string())
}

/// A decimal string in minor units of `exponent` decimal places: an
/// optional `-`, digits, and an optional `.` followed by 1 to `exponent`
/// digits. `None` for anything else, or out of range.
pub fn parse_amount(text: &str, exponent: u8) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return None,
        None => (digits, ""),
    };
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let places = u32::try_from(fraction.len()).ok()?;
    let exponent = u32::from(exponent);
    if places > exponent {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let fraction: i64 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    let value = whole
        .checked_mul(10i64.checked_pow(exponent)?)?
        .checked_add(fraction.checked_mul(10i64.checked_pow(exponent.checked_sub(places)?)?)?)?;
    if negative {
        value.checked_neg()
    } else {
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_to_the_base_minor_unit() {
        // 12.34 USD at 150.5 JPY is 1857.17 JPY.
        assert_eq!(
            to_base(1234, 2, Decimal::from_str("150.5").unwrap(), 0),
            Some(1857)
        );
        // 1000 JPY at 0.0067 USD is 6.70 USD.
        assert_eq!(
            to_base(1000, 0, Decimal::from_str("0.0067").unwrap(), 2),
            Some(670)
        );
        assert_eq!(to_base(-1234, 2, Decimal::ONE, 2), Some(-1234));
    }

    #[test]
    fn rounds_half_away_from_zero() {
        let half = Decimal::from_str("0.5").unwrap();
        assert_eq!(to_base(3, 0, half, 0), Some(2));
        assert_eq!(to_base(-3, 0, half, 0), Some(-2));
    }

    #[test]
    fn out_of_range_is_none() {
        assert_eq!(to_base(i64::MAX, 0, Decimal::from(1_000_000), 0), None);
    }

    #[test]
    fn rates_are_bounded() {
        assert_eq!(
            parse_rate("150.50").unwrap(),
            Decimal::from_str("150.5").unwrap()
        );
        for text in ["0", "-1", "abc", "1000000000000", "0.0000000000001"] {
            assert!(parse_rate(text).is_err(), "{text}");
        }
    }

    #[test]
    fn amounts_round_trip() {
        for (amount, exponent) in [(1234, 2), (-1234, 2), (1000, 0), (5, 3), (0, 2)] {
            let text = format_amount(amount, exponent);
            assert_eq!(parse_amount(&text, exponent), Some(amount), "{text}");
        }
        assert_eq!(format_amount(-1234, 2), "-12.34");
        assert_eq!(format_amount(1000, 0), "1000");
    }

    #[test]
    fn malformed_amounts_are_refused() {
        assert_eq!(parse_amount("1.234", 2), None);
        assert_eq!(parse_amount("1.5", 0), None);
        assert_eq!(parse_amount("1.", 2), None);
        assert_eq!(parse_amount(".5", 2), None);
        assert_eq!(parse_amount("1,000", 2), None);
        assert_eq!(parse_amount("99999999999999999999", 2), None);
        assert_eq!(parse_amount("12.3", 2), Some(1230));
    }
}
