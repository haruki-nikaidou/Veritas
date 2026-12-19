//! # `bookkeeping`: the family's books
//!
//! Members holding `bookkeeping.base` keep accounts of their own and record
//! their expenses, incomes and transfers; a transaction marked public is
//! seen by every member, without its account. Members holding
//! `bookkeeping.spend_control` see and change everyone's books. The module
//! keeps:
//!
//! - the currencies and their rates to the base currency
//!   ([`services::currency`]);
//! - the family's two-level expense and income categories
//!   ([`services::category`]);
//! - the accounts and their balances ([`services::account`]), the
//!   institutions they are held at ([`services::institution`]) and the
//!   transactions ([`services::transaction`]);
//! - the terms of the accounts that pay interest: term deposits, notice
//!   deposits and bonds ([`services::investment`]), paid out by hand or,
//!   at a maturity, by [`hooks::investment`];
//! - bills and subscriptions due on a schedule ([`services::recurring`]),
//!   recorded by hand or, for fixed amounts, by [`hooks::recurring`];
//! - links sharing one account or transaction ([`services::share`]);
//! - monthly sums ([`services::statistics`]).
//!
//! Every operation on a member's books takes a [`services::Reach`]: whose
//! books the caller may see and change.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

pub mod ai;
pub mod entities;
pub mod error;
pub mod hooks;
pub mod permissions;
pub mod rpc;
pub mod services;
pub mod utils;
