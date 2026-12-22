//! # `ai_agent`: AI applications on shared provider accounts
//!
//! Members holding `ai_agent.use` run AI applications through the LLM
//! provider accounts the operator holds, within a monthly budget in USD. The
//! module keeps:
//!
//! - the providers, their encrypted API keys and the models with their
//!   prices ([`services::provider`]);
//! - each member's budget and its hourly usage by provider and model
//!   ([`services::spend`]), counted from [`events::usage`] off the request
//!   path ([`hooks::usage`]);
//! - what every agent is given: the operator's system prompt and the
//!   JavaScript tool over the modules' AI toolsets ([`services::tools`]),
//!   and a Hindsight memory an application may use ([`services::memory`]);
//! - the runs themselves ([`services::run`]), which the application that
//!   starts one drives and keeps;
//! - the bug reports agents file about Veritas's tools
//!   ([`services::bug_report`]), through the module's own toolset ([`ai`]).
//!
//! An AI application is a module of its own that calls
//! [`services::run::StartRun`]; `home_agent` is one.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod ai;
pub mod config;
pub mod entities;
pub mod error;
pub mod events;
pub mod hooks;
pub mod permissions;
pub mod rpc;
pub mod services;
pub mod utils;
