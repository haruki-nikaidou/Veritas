//! What a model call costs, and whether a budget covers spending.
//!
//! Prices are micro-USD (1e-6 USD) per million tokens, so one token at a
//! price `p` costs `p` pico-USD, and `p / 1000` nano-USD. Costs are kept in
//! nano-USD (1e-9 USD), budgets in micro-USD.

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

/// The tokens of one model call, as the provider reported them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Every input token, cache reads and writes included.
    pub input: u64,
    pub cached_input: u64,
    pub cache_creation: u64,
    /// Every output token, reasoning included.
    pub output: u64,
    pub reasoning: u64,
}

impl Tokens {
    /// The counters of `usage`; one the provider did not report is `0`.
    pub fn from_usage(usage: &Usage) -> Self {
        Self {
            input: usage.input_tokens.unwrap_or(0),
            cached_input: usage.cached_input_tokens.unwrap_or(0),
            cache_creation: usage.cache_creation_input_tokens.unwrap_or(0),
            output: usage.output_tokens.unwrap_or(0),
            reasoning: usage.reasoning_tokens.unwrap_or(0),
        }
    }

    /// Whether the call counted nothing.
    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }
}

/// The cost of `tokens` at `prices`, in nano-USD, rounded down; saturates
/// at `u64::MAX`.
pub fn cost_nano_usd(tokens: &Tokens, prices: &Prices) -> u64 {
    let uncached = tokens
        .input
        .saturating_sub(tokens.cached_input)
        .saturating_sub(tokens.cache_creation);
    // Every product of two `u64`s fits in a `u128`; their sum of four may
    // not, so it saturates.
    let pico_usd = [
        (uncached, prices.input),
        (tokens.cached_input, prices.cached_input),
        (tokens.cache_creation, prices.cache_write),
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
        let tokens = Tokens {
            input: 1000,
            cached_input: 600,
            cache_creation: 300,
            output: 10,
            reasoning: 5,
        };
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
}
