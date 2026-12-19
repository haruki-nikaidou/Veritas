//! `bookkeeping`: the signed-in member's books.

use super::dto::{
    Account, Accounts, AddTransactionArgs, Added, Categories, Category, Payment, Transaction,
    Transactions, TransactionsArgs, Upcoming, UpcomingArgs,
};
use crate::entities::db::account::AccountId;
use crate::entities::db::category::CategoryId;
use crate::entities::db::currency::CurrencyCode;
use crate::entities::db::transaction::TransactionKind;
use crate::error::Error;
use crate::services::account::{AccountService, GetAccount, ListAccounts, exponent};
use crate::services::category::{CategoryService, ListCategories};
use crate::services::currency::{CurrencyService, ListCurrencies};
use crate::services::recurring::{ListUpcoming, RecurringService};
use crate::services::transaction::{
    Access, CreateTransaction, ListTransactions, NewTransaction, TransactionFilter,
    TransactionPage, TransactionService,
};
use crate::services::{Base, BaseGuard, Reach};
use crate::utils::date::{format_date, parse_date, today_utc};
use crate::utils::money::{format_amount, parse_amount};
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::{id, permits};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;
use std::collections::HashMap;
use time::{Date, Duration};

const ACCOUNTS: &str = "accounts";
const CATEGORIES: &str = "categories";
const TRANSACTIONS: &str = "transactions";
const UPCOMING: &str = "upcoming";
const ADD_TRANSACTION: &str = "add_transaction";

/// The default and largest look-ahead of `upcoming`, in days.
const DEFAULT_DAYS: u32 = 30;
const MAX_DAYS: u32 = 366;

pub struct Books {
    accounts: AccountService,
    categories: CategoryService,
    currencies: CurrencyService,
    transactions: TransactionService,
    recurring: RecurringService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
}

/// What a model is told about `error`: its own words, but for an internal
/// one.
fn tool_error(error: Error) -> ToolError {
    match error {
        Error::Internal(error) => error.into(),
        error => ToolError::new(error.to_string()),
    }
}

fn invalid() -> ToolError {
    ToolError::new("invalid input")
}

/// A day `YYYY-MM-DD`.
fn day(text: &str) -> Result<Date, ToolError> {
    parse_date(text.trim()).map_err(|_| ToolError::new("invalid date"))
}

impl Books {
    pub fn new(
        accounts: AccountService,
        categories: CategoryService,
        currencies: CurrencyService,
        transactions: TransactionService,
        recurring: RecurringService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            accounts,
            categories,
            currencies,
            transactions,
            recurring,
            resolver,
            ops: vec![
                OpSpec::new(
                    ACCOUNTS,
                    "The member's own accounts by institution, then name, archived ones \
                     included, each with its balance: a decimal string in the account's \
                     currency. Two accounts may share a name at different institutions.",
                    Effect::Read,
                )
                .output::<Accounts>(),
                OpSpec::new(
                    CATEGORIES,
                    "The family's expense and income categories; a subcategory names its \
                     parent.",
                    Effect::Read,
                )
                .output::<Categories>(),
                OpSpec::new(
                    TRANSACTIONS,
                    "Transactions newest first: the member's own, and every member's public \
                     ones (without their account). Amounts are positive decimal strings in \
                     the transaction's currency; the kind gives the direction.",
                    Effect::Read,
                )
                .input::<TransactionsArgs>()
                .output::<Transactions>(),
                OpSpec::new(
                    UPCOMING,
                    "Bills and subscriptions due from now until `days` ahead, overdue ones \
                     included: the member's own and every member's public ones. Amounts are \
                     decimal strings in the payment's currency; none when it varies.",
                    Effect::Read,
                )
                .input::<UpcomingArgs>()
                .output::<Upcoming>(),
                OpSpec::new(
                    ADD_TRANSACTION,
                    "Record an expense or income in one of the member's accounts; `amount` is \
                     a positive decimal string in the account's currency. Cannot record \
                     transfers. Outputs the new transaction's ID.",
                    Effect::Create,
                )
                .input::<AddTransactionArgs>()
                .output::<Added>(),
            ],
        }
    }

    async fn guard(&self, caller: &Caller) -> Result<BaseGuard, ToolError> {
        Ok(guard::<_, Base>(&self.resolver, caller.clone(), Organization).await?)
    }

    /// The member's own books.
    async fn reach(&self, caller: &Caller) -> Result<Reach, ToolError> {
        Ok(Reach::Own(self.guard(caller).await?))
    }

    /// The exponent of every currency.
    async fn exponents(&self, caller: &Caller) -> Result<HashMap<CurrencyCode, u8>, ToolError> {
        let guard = self.guard(caller).await?;
        let currencies = self
            .currencies
            .process(ListCurrencies { guard })
            .await
            .map_err(tool_error)?;
        currencies
            .into_iter()
            .map(|currency| {
                Ok((
                    currency.code,
                    exponent(currency.exponent).map_err(tool_error)?,
                ))
            })
            .collect()
    }

    #[tracing::instrument(skip_all)]
    async fn list_accounts(&self, caller: &Caller) -> Result<Value, ToolError> {
        let reach = self.reach(caller).await?;
        let views = self
            .accounts
            .process(ListAccounts {
                reach,
                include_archived: true,
            })
            .await
            .map_err(tool_error)?;
        let mut accounts = Vec::with_capacity(views.len());
        for view in views {
            let row = view.row;
            accounts.push(Account {
                id: row.id.0.to_string(),
                name: row.name,
                institution: row.institution_name,
                kind: row.kind.as_str().to_owned(),
                balance: format_amount(row.balance, exponent(row.exponent).map_err(tool_error)?),
                currency: row.currency.0,
                archived: row.archived_at.is_some(),
            });
        }
        encode(Accounts { accounts })
    }

    #[tracing::instrument(skip_all)]
    async fn list_categories(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = self.guard(caller).await?;
        let rows = self
            .categories
            .process(ListCategories { guard })
            .await
            .map_err(tool_error)?;
        encode(Categories {
            categories: rows
                .into_iter()
                .map(|row| Category {
                    id: row.id.0.to_string(),
                    kind: row.kind.as_str().to_owned(),
                    name: row.name,
                    parent_id: row.parent_id.map(|id| id.0.to_string()),
                })
                .collect(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn list_transactions(
        &self,
        caller: &Caller,
        args: TransactionsArgs,
    ) -> Result<Value, ToolError> {
        let filter = TransactionFilter {
            account: args
                .account_id
                .as_deref()
                .map(id)
                .transpose()?
                .map(AccountId),
            from: args.from.as_deref().map(day).transpose()?,
            to: args.to.as_deref().map(day).transpose()?,
            ..TransactionFilter::default()
        };
        let exponents = self.exponents(caller).await?;
        let reach = self.reach(caller).await?;
        let (views, _) = self
            .transactions
            .process(ListTransactions {
                reach,
                filter,
                page: TransactionPage {
                    size: args.limit.unwrap_or(0),
                    after: None,
                },
            })
            .await
            .map_err(tool_error)?;
        let transactions = views
            .into_iter()
            .map(|view| {
                let row = view.row;
                let exponent = exponents.get(&row.currency).copied().unwrap_or(0);
                Transaction {
                    id: row.id.0.to_string(),
                    occurred_on: format_date(row.occurred_on),
                    kind: row.kind.as_str().to_owned(),
                    amount: format_amount(row.amount, exponent),
                    currency: row.currency.0,
                    payee: row.payee,
                    note: row.note,
                    category_id: row.category_id.map(|id| id.0.to_string()),
                    public: row.public,
                    owner_name: view.owner_name,
                    account_id: (view.access == Access::Reach)
                        .then(|| row.account_id.0.to_string()),
                }
            })
            .collect();
        encode(Transactions { transactions })
    }

    #[tracing::instrument(skip_all)]
    async fn upcoming(&self, caller: &Caller, args: UpcomingArgs) -> Result<Value, ToolError> {
        let days = args.days.unwrap_or(DEFAULT_DAYS).min(MAX_DAYS);
        let until = today_utc()
            .checked_add(Duration::days(i64::from(days)))
            .ok_or_else(invalid)?;
        let exponents = self.exponents(caller).await?;
        let reach = self.reach(caller).await?;
        let views = self
            .recurring
            .process(ListUpcoming { reach, until })
            .await
            .map_err(tool_error)?;
        let payments = views
            .into_iter()
            .filter_map(|view| {
                let row = view.row;
                let exponent = exponents.get(&row.currency).copied().unwrap_or(0);
                Some(Payment {
                    id: row.id.0.to_string(),
                    due_on: format_date(row.next_due_on?),
                    name: row.name,
                    kind: row.kind.as_str().to_owned(),
                    platform: row.platform,
                    amount: row.amount.map(|amount| format_amount(amount, exponent)),
                    currency: row.currency.0,
                    public: row.public,
                    auto_record: row.auto_record,
                })
            })
            .collect();
        encode(Upcoming { payments })
    }

    #[tracing::instrument(skip_all)]
    async fn add_transaction(
        &self,
        caller: &Caller,
        args: AddTransactionArgs,
    ) -> Result<Value, ToolError> {
        let kind = match args.kind.as_str() {
            "expense" => TransactionKind::Expense,
            "income" => TransactionKind::Income,
            _ => return Err(ToolError::new("kind must be expense or income")),
        };
        let account = AccountId(id(&args.account_id)?);
        let category = args
            .category_id
            .as_deref()
            .map(id)
            .transpose()?
            .map(CategoryId);
        let occurred_on = match args.occurred_on.as_deref() {
            Some(text) => day(text)?,
            None => today_utc(),
        };
        let view = self
            .accounts
            .process(GetAccount {
                reach: self.reach(caller).await?,
                id: account,
            })
            .await
            .map_err(tool_error)?;
        let amount = parse_amount(
            &args.amount,
            exponent(view.row.exponent).map_err(tool_error)?,
        )
        .filter(|amount| *amount > 0)
        .ok_or_else(|| ToolError::new("invalid amount"))?;
        let created = self
            .transactions
            .process(CreateTransaction {
                reach: self.reach(caller).await?,
                input: NewTransaction {
                    account,
                    kind,
                    amount,
                    transfer_account: None,
                    transfer_amount: None,
                    category,
                    occurred_on,
                    payee: args.payee.unwrap_or_default(),
                    note: args.note.unwrap_or_default(),
                    public: args.public.unwrap_or(false),
                },
            })
            .await
            .map_err(tool_error)?;
        encode(Added {
            id: created.row.id.0.to_string(),
        })
    }
}

impl Toolset for Books {
    fn namespace(&self) -> &'static str {
        "bookkeeping"
    }

    fn description(&self) -> &'static str {
        "The signed-in member's bookkeeping: accounts, transactions, categories and upcoming recurring payments."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// Every operation proves [`Base`].
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            if permits::<_, Base>(&self.resolver, caller, Organization).await? {
                Ok(vec![
                    ACCOUNTS,
                    CATEGORIES,
                    TRANSACTIONS,
                    UPCOMING,
                    ADD_TRANSACTION,
                ])
            } else {
                Ok(Vec::new())
            }
        })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                ACCOUNTS => self.list_accounts(caller).await,
                CATEGORIES => self.list_categories(caller).await,
                TRANSACTIONS => self.list_transactions(caller, decode(args)?).await,
                UPCOMING => self.upcoming(caller, decode(args)?).await,
                ADD_TRANSACTION => self.add_transaction(caller, decode(args)?).await,
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
