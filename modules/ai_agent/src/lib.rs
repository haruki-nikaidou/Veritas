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
//! - what every agent is given: the operator's system prompt, skills, the
//!   JavaScript tool over the modules' AI toolsets ([`services::tools`]) and
//!   a Hindsight memory ([`services::memory`]);
//! - the runs themselves ([`services::run`]), whose output streams through
//!   Redis to `RunService.SubscribeRun`.
//!
//! No AI application ships yet: an application is a caller of
//! [`services::run::RunAgent`] with its own
//! [`AgentProfile`](services::run::AgentProfile).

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
pub mod services;
pub mod utils;
