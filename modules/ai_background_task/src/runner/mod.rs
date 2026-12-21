//! The task runner: a program beside the tools that claims tasks from
//! `app-server`, downloads their inputs from the bucket, builds the tool's
//! command line from the task's typed job ([`argv`]), runs it in a sandbox
//! without network ([`sandbox`]) and uploads what it wrote. Its own
//! `bdinfo` reads Blu-ray folders ([`bdinfo`]), called as a function: the
//! runner never starts itself.

pub mod argv;
pub mod bdinfo;
pub mod sandbox;
mod uplink;
mod work;

pub use uplink::{RunnerConfig, RunnerError, run};
