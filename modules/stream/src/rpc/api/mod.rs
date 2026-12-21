//! The `api` services: callable by any authenticated caller, each call
//! guarded by the permission proof.

mod bucket;
mod convert;
mod intake;
mod library;
mod packaging;
mod playback;

pub use bucket::BucketRpc;
pub use intake::IntakeRpc;
pub use library::LibraryRpc;
pub use packaging::PackagingRpc;
pub use playback::PlaybackRpc;
