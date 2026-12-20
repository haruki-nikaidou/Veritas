//! The task runner: a program beside the tools that claims tasks from
//! `app-server`, downloads their inputs from the bucket, runs the tool in
//! a sandbox without network ([`sandbox`]) and uploads what it wrote. Its
//! own `bdinfo` tool reads Blu-ray folders ([`bdinfo`]).

pub mod bdinfo;
pub mod sandbox;
mod uplink;
mod work;

pub use uplink::{RunnerConfig, RunnerError, run};
