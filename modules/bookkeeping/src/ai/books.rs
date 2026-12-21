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
use ai_toolset::{Effect, NoArgs, OnOrganization, Operation, Operations, ToolError, Toolbox};
use base::ai::id;
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use std::collections::HashMap;
use time::{Date, Duration};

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
        }
    }

    /// A further proof of [`Base`] for `caller`, beyond the operation's own.
    async fn guard(&self, caller: Caller) -> Result<BaseGuard, ToolError> {
        Ok(guard::<_, Base>(&self.resolver, caller, Organization).await?)
    }

    /// The exponent of every currency.
    async fn exponents(&self, guard: BaseGuard) -> Result<HashMap<CurrencyCode, u8>, ToolError> {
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
}

impl Toolbox for Books {
    const NAMESPACE: &'static str = "bookkeeping";
    const DESCRIPTION: &'static str = "The signed-in member's bookkeeping: accounts, transactions, categories and upcoming recurring payments.";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<ListAccountsOp>()
            .with::<ListCategoriesOp>()
            .with::<ListTransactionsOp>()
            .with::<UpcomingOp>()
            .with::<AddTransactionOp>()
    }
}

/// `accounts`: the member's own accounts with their balances.
struct ListAccountsOp;

impl Operation<Books> for ListAccountsOp {
    const NAME: &'static str = "accounts";
    const DESCRIPTION: &'static str = "The member's own accounts by institution, then name, archived ones \
         included, each with its balance: a decimal string in the account's \
         currency. Two accounts may share a name at different institutions.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = Accounts;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(books: &Books, guard: BaseGuard, _: NoArgs) -> Result<Accounts, ToolError> {
        let views = books
            .accounts
            .process(ListAccounts {
                reach: Reach::Own(guard),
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
        Ok(Accounts { accounts })
    }
}

/// `categories`: the family's categories.
struct ListCategoriesOp;

impl Operation<Books> for ListCategoriesOp {
    const NAME: &'static str = "categories";
    const DESCRIPTION: &'static str = "The family's expense and income categories; a subcategory names its \
         parent.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = Categories;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(books: &Books, guard: BaseGuard, _: NoArgs) -> Result<Categories, ToolError> {
        let rows = books
            .categories
            .process(ListCategories { guard })
            .await
            .map_err(tool_error)?;
        Ok(Categories {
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
}

/// `transactions`: own and public transactions, newest first.
struct ListTransactionsOp;

impl Operation<Books> for ListTransactionsOp {
    const NAME: &'static str = "transactions";
    const DESCRIPTION: &'static str = "Transactions newest first: the member's own, and every member's public \
         ones (without their account). Amounts are positive decimal strings in \
         the transaction's currency; the kind gives the direction.";
    const EFFECT: Effect = Effect::Read;
    type Args = TransactionsArgs;
    type Output = Transactions;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        books: &Books,
        guard: BaseGuard,
        args: TransactionsArgs,
    ) -> Result<Transactions, ToolError> {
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
        let caller = guard.subject().caller.clone();
        let exponents = books.exponents(guard).await?;
        let reach = Reach::Own(books.guard(caller).await?);
        let (views, _) = books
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
        Ok(Transactions { transactions })
    }
}

/// `upcoming`: recurring payments due soon.
struct UpcomingOp;

impl Operation<Books> for UpcomingOp {
    const NAME: &'static str = "upcoming";
    const DESCRIPTION: &'static str = "Bills and subscriptions due from now until `days` ahead, overdue ones \
         included: the member's own and every member's public ones. Amounts are \
         decimal strings in the payment's currency; none when it varies.";
    const EFFECT: Effect = Effect::Read;
    type Args = UpcomingArgs;
    type Output = Upcoming;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        books: &Books,
        guard: BaseGuard,
        args: UpcomingArgs,
    ) -> Result<Upcoming, ToolError> {
        let days = args.days.unwrap_or(DEFAULT_DAYS).min(MAX_DAYS);
        let until = today_utc()
            .checked_add(Duration::days(i64::from(days)))
            .ok_or_else(invalid)?;
        let caller = guard.subject().caller.clone();
        let exponents = books.exponents(guard).await?;
        let reach = Reach::Own(books.guard(caller).await?);
        let views = books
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
        Ok(Upcoming { payments })
    }
}

/// `add_transaction`: record an expense or income in an own account.
struct AddTransactionOp;

impl Operation<Books> for AddTransactionOp {
    const NAME: &'static str = "add_transaction";
    const DESCRIPTION: &'static str = "Record an expense or income in one of the member's accounts; `amount` is \
         a positive decimal string in the account's currency. Cannot record \
         transfers. Outputs the new transaction's ID.";
    const EFFECT: Effect = Effect::Create;
    type Args = AddTransactionArgs;
    type Output = Added;
    type Scope = OnOrganization;
    type Rule = Base;

    async fn run(
        books: &Books,
        guard: BaseGuard,
        args: AddTransactionArgs,
    ) -> Result<Added, ToolError> {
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
        let caller = guard.subject().caller.clone();
        let view = books
            .accounts
            .process(GetAccount {
                reach: Reach::Own(guard),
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
        let created = books
            .transactions
            .process(CreateTransaction {
                reach: Reach::Own(books.guard(caller).await?),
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
        Ok(Added {
            id: created.row.id.0.to_string(),
        })
    }
}
