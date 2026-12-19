//! Times as the tables store them.

use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

/// `at` in UTC, as the tables store it.
pub fn utc(at: OffsetDateTime) -> PrimitiveDateTime {
    let at = at.to_offset(UtcOffset::UTC);
    PrimitiveDateTime::new(at.date(), at.time())
}
