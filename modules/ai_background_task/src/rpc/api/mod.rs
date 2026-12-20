//! The `api` services: callable by any authenticated caller, each call
//! guarded by the permission proof.

pub mod runner;

pub use runner::RunnerRpc;
