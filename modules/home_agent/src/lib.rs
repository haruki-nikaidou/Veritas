//! # `home_agent`: each member's own assistant
//!
//! A long-lived agent for a member of the family, run inside `app-server`
//! on Veritas's own models and budgets (`ai_agent`). The module keeps:
//!
//! - the member's conversations and what was said in them, in PostgreSQL
//!   ([`services::session`]), with the earlier part of a long one
//!   summarized ([`utils::compaction`]);
//! - the turns: one message and the agent's reply, run in the process that
//!   took it and streamed through Redis ([`services::turn`]);
//! - the agent's only tool, JavaScript over the modules' AI toolsets and
//!   the module's own script objects ([`services::hosts`]): a virtual file
//!   system over S3 ([`services::files`]), the member's skills
//!   ([`services::skills`]), structured memory ([`services::memory`]) and
//!   the web ([`services::web`]);
//! - the member's approval of every operation that destroys something
//!   ([`services::approval`]);
//! - long tool runs as `ai_background_task` tasks ([`services::hosts`]'s
//!   `tasks`), and the end of each copy or task as a notice to the agent,
//!   told in a turn of its own even when nobody is there
//!   ([`services::notice`], [`hooks`]), after which the member is
//!   notified if the agent set `notifyUser` in it
//!   ([`services::hosts::turn`]).
//!
//! It has no permission or toolset of its own: using it takes
//! `ai_agent.use`, and its search backend `ai_agent.manage`. A module that
//! calls `ai_agent` may not offer a toolset, since `ai_agent` calls them.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod config;
pub mod entities;
pub mod error;
pub mod events;
pub mod hooks;
pub mod rpc;
pub mod services;
pub mod utils;
