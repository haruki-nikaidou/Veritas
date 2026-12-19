//! `app.bookkeeping.api`: one `<Subject>Rpc` per proto service, for the api
//! listener. A handler reads the caller, decodes the request, proves the
//! rule (a guard, or the caller's [`Reach`](crate::services::Reach)) and
//! calls the service.

mod account;
mod category;
pub mod convert;
mod currency;
mod institution;
mod investment;
mod recurring;
mod share;
mod statistics;
mod transaction;

pub use account::AccountRpc;
pub use category::CategoryRpc;
pub use currency::CurrencyRpc;
pub use institution::InstitutionRpc;
pub use investment::InvestmentRpc;
pub use recurring::RecurringRpc;
pub use share::ShareRpc;
pub use statistics::StatisticsRpc;
pub use transaction::TransactionRpc;
