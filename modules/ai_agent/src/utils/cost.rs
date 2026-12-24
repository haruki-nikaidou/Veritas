//! What a model call costs, and whether a budget covers spending.
//!
//! Prices are micro-USD (1e-6 USD) per million tokens, so one token at a
//! price `p` costs `p` pico-USD, and `p / 1000` nano-USD. Costs are kept in
//! nano-USD (1e-9 USD), budgets in micro-USD.

use rig::catalog::Pricing;
use rig::completion::Usage;

/// A model's prices, in micro-USD per million tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Prices {
    /// Input that is neither a cache read nor a cache write.
    pub input: u64,
    pub output: u64,
    /// Input read from the provider's cache.
    pub cached_input: u64,
    /// Input written to the provider's cache.
    pub cache_write: u64,
}

/// The tokens of one model call by the price they have: none is in two
/// counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Input read from the provider's cache.
    pub cached_input: u64,
    /// Input written to the provider's cache.
    pub cache_write: u64,
    /// The rest of the input.
    pub input: u64,
    /// Every output token, reasoning included.
    pub output: u64,
}

impl Tokens {
    /// The counters of `usage`, whose input includes cache reads and
    /// writes; one the provider did not report is `0`.
    pub fn from_usage(usage: &Usage) -> Self {
        let cached_input = usage.cached_input_tokens.unwrap_or(0);
        let cache_write = usage.cache_creation_input_tokens.unwrap_or(0);
        Self {
            cached_input,
            cache_write,
            input: usage
                .input_tokens
                .unwrap_or(0)
                .saturating_sub(cached_input)
                .saturating_sub(cache_write),
            output: usage.output_tokens.unwrap_or(0),
        }
    }

    /// Every input token, cache reads and writes included.
    pub const fn all_input(&self) -> u64 {
        self.cached_input
            .saturating_add(self.cache_write)
            .saturating_add(self.input)
    }

    /// Whether the call counted nothing.
    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }
}

/// The cost of `tokens` at `prices`, in nano-USD, rounded down; saturates
/// at `u64::MAX`.
pub fn cost_nano_usd(tokens: &Tokens, prices: &Prices) -> u64 {
    // Every product of two `u64`s fits in a `u128`; their sum of four may
    // not, so it saturates.
    let pico_usd = [
        (tokens.input, prices.input),
        (tokens.cached_input, prices.cached_input),
        (tokens.cache_write, prices.cache_write),
        (tokens.output, prices.output),
    ]
    .into_iter()
    .fold(0_u128, |sum, (count, price)| {
        sum.saturating_add(u128::from(count).saturating_mul(u128::from(price)))
    });
    u64::try_from(pico_usd / 1000).unwrap_or(u64::MAX)
}

/// Whether `spent_nano_usd` leaves some of `budget_micro_usd`. A budget of
/// `0` never does.
pub fn within_budget(spent_nano_usd: u64, budget_micro_usd: u64) -> bool {
    spent_nano_usd < budget_micro_usd.saturating_mul(1000)
}

/// `pricing`, rig's catalog prices in USD per million tokens, as
/// [`Prices`]. A cache price the catalog doesn't know is the input price.
/// `None` when a price is negative, not a number, or beyond what the table
/// stores.
pub fn catalog_prices(pricing: &Pricing) -> Option<Prices> {
    let input = micro_usd(pricing.input)?;
    Some(Prices {
        input,
        output: micro_usd(pricing.output)?,
        cached_input: pricing.cache_read.map_or(Some(input), micro_usd)?,
        cache_write: pricing.cache_write.map_or(Some(input), micro_usd)?,
    })
}

/// `usd` in micro-USD, rounded; `None` outside 0 to `i64::MAX`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn micro_usd(usd: f64) -> Option<u64> {
    let micro = (usd * 1_000_000.0).round();
    // `i64::MAX as f64` is 2^63, one past the range, so `<` keeps it out.
    (micro >= 0.0 && micro < i64::MAX as f64).then_some(micro as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_priced_per_million_tokens() {
        let tokens = Tokens {
            input: 1000,
            ..Tokens::default()
        };
        let prices = Prices {
            input: 15_000_000,
            ..Prices::default()
        };
        // 1000 tokens at 15 USD per million: 0.015 USD.
        assert_eq!(cost_nano_usd(&tokens, &prices), 15_000_000);
    }

    #[test]
    fn cache_reads_and_writes_are_priced_at_their_own_rate() {
        // As the provider reports them: the input includes the cache's.
        let mut usage = Usage::default();
        usage.input_tokens = Some(1000);
        usage.cached_input_tokens = Some(600);
        usage.cache_creation_input_tokens = Some(300);
        usage.output_tokens = Some(10);
        usage.reasoning_tokens = Some(5);
        let tokens = Tokens::from_usage(&usage);
        assert_eq!(
            tokens,
            Tokens {
                cached_input: 600,
                cache_write: 300,
                input: 100,
                output: 10,
            }
        );
        assert_eq!(tokens.all_input(), 1000);
        let prices = Prices {
            input: 1_000_000,
            output: 2_000_000,
            cached_input: 100_000,
            cache_write: 10_000_000,
        };
        // 100 uncached at 1, 600 cached at 0.1, 300 written at 10, 10 out
        // at 2, in micro-USD per token / 1e6 → nano-USD.
        assert_eq!(
            cost_nano_usd(&tokens, &prices),
            100_000 + 60_000 + 3_000_000 + 20_000
        );
    }

    #[test]
    fn a_zero_budget_is_never_within() {
        assert!(!within_budget(0, 0));
        assert!(within_budget(999, 1));
        assert!(!within_budget(1000, 1));
    }

    #[test]
    fn overflow_saturates() {
        let tokens = Tokens {
            input: u64::MAX,
            output: u64::MAX,
            ..Tokens::default()
        };
        let prices = Prices {
            input: u64::MAX,
            output: u64::MAX,
            ..Prices::default()
        };
        assert_eq!(cost_nano_usd(&tokens, &prices), u64::MAX);
        assert!(within_budget(u64::MAX - 1, u64::MAX));
    }

    #[test]
    fn catalog_prices_are_micro_usd_with_input_for_unknown_cache_prices() {
        let pricing = Pricing::new(1.25, 10.0).with_cache_read(0.125);
        assert_eq!(
            catalog_prices(&pricing),
            Some(Prices {
                input: 1_250_000,
                output: 10_000_000,
                cached_input: 125_000,
                cache_write: 1_250_000,
            })
        );
    }

    #[test]
    fn catalog_prices_round_to_the_micro_usd() {
        let pricing = Pricing::new(0.000_000_4, 0.000_000_6);
        assert_eq!(
            catalog_prices(&pricing).map(|prices| (prices.input, prices.output)),
            Some((0, 1))
        );
    }

    #[test]
    fn catalog_prices_the_table_cannot_store_are_none() {
        assert_eq!(catalog_prices(&Pricing::new(-1.0, 1.0)), None);
        assert_eq!(catalog_prices(&Pricing::new(1.0, f64::NAN)), None);
        assert_eq!(catalog_prices(&Pricing::new(1.0, f64::INFINITY)), None);
        assert_eq!(catalog_prices(&Pricing::new(1.0, 1e13)), None);
        assert_eq!(
            catalog_prices(&Pricing::new(1.0, 1.0).with_cache_write(-0.5)),
            None
        );
    }
}
