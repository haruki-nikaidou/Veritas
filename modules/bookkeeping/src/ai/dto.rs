//! The arguments and results of the operations. Amounts are decimal strings
//! in major units of their currency (`"12.34"` USD, `"1490"` JPY); days are
//! `YYYY-MM-DD`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, JsonSchema)]
pub struct Accounts {
    /// By institution (those at none last), then name; archived ones
    /// included.
    pub accounts: Vec<Account>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Account {
    pub id: String,
    /// Unique among the member's accounts at the same institution.
    pub name: String,
    /// The bank or broker it is held at; unset for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub institution: Option<String>,
    /// `cash`, `bank`, `credit_card`, `e_money`, `investment` or `other`.
    pub kind: String,
    /// ISO 4217 code.
    pub currency: String,
    /// In the account's currency; may be negative.
    pub balance: String,
    pub archived: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Categories {
    pub categories: Vec<Category>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Category {
    pub id: String,
    /// `expense` or `income`.
    pub kind: String,
    pub name: String,
    /// Set for a subcategory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct TransactionsArgs {
    /// Only this account's transactions (one of the member's own).
    pub account_id: Option<String>,
    /// First day, inclusive, `YYYY-MM-DD`.
    pub from: Option<String>,
    /// Last day, inclusive, `YYYY-MM-DD`.
    pub to: Option<String>,
    /// How many, newest first: 50 by default, at most 200.
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Transactions {
    /// Newest first.
    pub transactions: Vec<Transaction>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Transaction {
    pub id: String,
    pub occurred_on: String,
    /// `expense`, `income` or `transfer`.
    pub kind: String,
    /// Positive, in `currency`.
    pub amount: String,
    pub currency: String,
    pub payee: String,
    pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
    /// Seen by every member.
    pub public: bool,
    /// Whose books it is in.
    pub owner_name: String,
    /// Unset for another member's public transaction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct UpcomingArgs {
    /// Days ahead from today (UTC): 30 by default, at most 366.
    pub days: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Upcoming {
    /// By due date; overdue ones first.
    pub payments: Vec<Payment>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Payment {
    pub id: String,
    pub name: String,
    /// `bill` or `subscription`.
    pub kind: String,
    /// The subscription's platform, e.g. `netflix`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// Unset: the amount varies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    pub currency: String,
    pub due_on: String,
    pub public: bool,
    /// Recorded automatically on its due date.
    pub auto_record: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddTransactionArgs {
    /// One of the member's own accounts.
    pub account_id: String,
    /// `expense` or `income`.
    pub kind: String,
    /// Positive decimal string in the account's currency, e.g. `"12.34"`.
    pub amount: String,
    /// `YYYY-MM-DD`; unset: today (UTC).
    pub occurred_on: Option<String>,
    pub payee: Option<String>,
    pub note: Option<String>,
    /// A category of the same kind.
    pub category_id: Option<String>,
    /// Seen by every member.
    pub public: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Added {
    pub id: String,
}
