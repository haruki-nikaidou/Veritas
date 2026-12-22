//! What the metadata providers are asked, and how often: AniDB bans a
//! client that asks twice for the same or more than once every 2 seconds.

use kanau::{RkyvMessageDe, RkyvMessageSer};
use std::time::Duration;
use wakuwaku::entity::redis::collection::cache::Cache;
use wakuwaku::entity::redis::collection::lock::Lock;
use wakuwaku::entity::redis::collection::token_bucket_limiter::{Rate, TokenBucket};

/// AniDB's answers about an anime, for a day, by the big-endian bytes of
/// its ID.
pub const ANIDB_ANIME: Cache<[u8], CachedAnime> =
    Cache::new("stream_anidb_anime", Duration::from_secs(24 * 60 * 60));

/// AniDB's answer about an anime.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
    RkyvMessageSer,
    RkyvMessageDe,
)]
pub struct CachedAnime {
    pub xml: String,
}

/// The one name in [`ANIDB_REQUESTS`].
pub const ANIDB_REQUESTS_NAME: &str = "anidb";

/// The requests left to AniDB's API: one every 2 seconds.
pub const ANIDB_REQUESTS: TokenBucket<str> = TokenBucket::new(
    "stream_anidb_requests",
    1,
    Rate::new(1, Duration::from_secs(2)),
);

/// Held by a metadata job under its own name, [`MATCH_LOCK_NAME`] or
/// [`ANIDB_TITLES_LOCK_NAME`]; it expires after 15 minutes if a replica
/// dies holding it.
pub const METADATA_LOCK: Lock<str> = Lock::new("stream_metadata", Duration::from_secs(15 * 60));

/// The matching job's name in [`METADATA_LOCK`].
pub const MATCH_LOCK_NAME: &str = "match";
/// The name in [`METADATA_LOCK`] of the job that loads AniDB's title list.
pub const ANIDB_TITLES_LOCK_NAME: &str = "anidb_titles";
