//! # `service_storage`: S3 storage other modules keep members' files in
//!
//! Members' files live in one S3-compatible bucket ([`services::bucket`]),
//! kept on their behalf by other modules. Members never reach it directly:
//! a consuming module declares a [`Scope`](scope::Scope), its own area, and
//! holds a [`Storage`](services::storage::Storage) that reaches only
//! `<member>/<scope>/…`. The module keeps:
//!
//! - the bucket's connection and its encrypted secret key
//!   ([`services::backend`]);
//! - each member's byte limit over every scope together, the site default
//!   (`@service_storage/quota`) or a limit of the member's own, and the
//!   bytes charged to it ([`services::quota`]);
//! - one row per object, so every write is charged before it is uploaded
//!   ([`services::storage`]);
//! - objects a program on another machine uploads or downloads itself,
//!   reserved and confirmed by the server ([`services::transfer`]);
//! - grants: tokens a member's module issues so another module's operation
//!   reaches one file or directory, and [`events::work::WorkEnded`], the
//!   end of work done there ([`services::grant`]).
//!
//! A purged member's objects are deleted by [`hooks::purge`]; uploads that
//! never finished are released by [`hooks::stale_uploads`].

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod config;
pub mod entities;
pub mod error;
pub mod events;
pub mod hooks;
pub mod permissions;
pub mod rpc;
pub mod scope;
pub mod services;
pub mod utils;
