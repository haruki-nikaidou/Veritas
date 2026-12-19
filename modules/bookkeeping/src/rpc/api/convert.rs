//! Conversions between the wire and the services' values, shared by the
//! handlers. Every malformed value is `InvalidInput`.

use crate::entities::db::account::AccountKind;
use crate::entities::db::category::{CategoryEntity, CategoryKind};
use crate::entities::db::currency::CurrencyEntity;
use crate::entities::db::investment::InvestmentKind;
use crate::entities::db::recurring_payment::{IntervalUnit, RecurringKind};
use crate::entities::db::share_link::ShareLinkEntity;
use crate::entities::db::transaction::{TransactionId, TransactionKind};
use crate::services::account::AccountView;
use crate::services::institution::InstitutionView;
use crate::services::investment::InvestmentView;
use crate::services::recurring::RecurringView;
use crate::services::transaction::{Access, Cursor, TransactionPage, TransactionView};
use crate::utils::date::{format_date, parse_date};
use app_protobuf::bookkeeping::api as pb;
use app_protobuf::membership::api::PageRequest;
use base::Error;
use base::rpc::convert::{timestamp, uuid};
use time::Date;
use uuid::Uuid;

/// A calendar day `YYYY-MM-DD`.
pub fn date(text: &str) -> Result<Date, Error> {
    parse_date(text)
}

/// An optional calendar day.
pub fn optional_date(text: Option<&str>) -> Result<Option<Date>, Error> {
    text.map(parse_date).transpose()
}

/// An optional UUID string.
pub fn optional_uuid(text: Option<&str>) -> Result<Option<Uuid>, Error> {
    text.map(uuid).transpose()
}

pub fn account_kind(value: i32) -> Result<AccountKind, Error> {
    match pb::AccountKind::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::AccountKind::Unspecified => Err(Error::InvalidInput),
        pb::AccountKind::Cash => Ok(AccountKind::Cash),
        pb::AccountKind::Bank => Ok(AccountKind::Bank),
        pb::AccountKind::CreditCard => Ok(AccountKind::CreditCard),
        pb::AccountKind::EMoney => Ok(AccountKind::EMoney),
        pb::AccountKind::Investment => Ok(AccountKind::Investment),
        pb::AccountKind::Other => Ok(AccountKind::Other),
    }
}

const fn account_kind_wire(kind: AccountKind) -> pb::AccountKind {
    match kind {
        AccountKind::Cash => pb::AccountKind::Cash,
        AccountKind::Bank => pb::AccountKind::Bank,
        AccountKind::CreditCard => pb::AccountKind::CreditCard,
        AccountKind::EMoney => pb::AccountKind::EMoney,
        AccountKind::Investment => pb::AccountKind::Investment,
        AccountKind::Other => pb::AccountKind::Other,
    }
}

pub fn category_kind(value: i32) -> Result<CategoryKind, Error> {
    match pb::CategoryKind::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::CategoryKind::Unspecified => Err(Error::InvalidInput),
        pb::CategoryKind::Expense => Ok(CategoryKind::Expense),
        pb::CategoryKind::Income => Ok(CategoryKind::Income),
    }
}

pub const fn category_kind_wire(kind: CategoryKind) -> pb::CategoryKind {
    match kind {
        CategoryKind::Expense => pb::CategoryKind::Expense,
        CategoryKind::Income => pb::CategoryKind::Income,
    }
}

/// A transaction kind; `None` for unspecified, which a filter reads as any.
pub fn transaction_kind(value: i32) -> Result<Option<TransactionKind>, Error> {
    match pb::TransactionKind::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::TransactionKind::Unspecified => Ok(None),
        pb::TransactionKind::Expense => Ok(Some(TransactionKind::Expense)),
        pb::TransactionKind::Income => Ok(Some(TransactionKind::Income)),
        pb::TransactionKind::Transfer => Ok(Some(TransactionKind::Transfer)),
    }
}

const fn transaction_kind_wire(kind: TransactionKind) -> pb::TransactionKind {
    match kind {
        TransactionKind::Expense => pb::TransactionKind::Expense,
        TransactionKind::Income => pb::TransactionKind::Income,
        TransactionKind::Transfer => pb::TransactionKind::Transfer,
    }
}

pub fn recurring_kind(value: i32) -> Result<RecurringKind, Error> {
    match pb::RecurringKind::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::RecurringKind::Unspecified => Err(Error::InvalidInput),
        pb::RecurringKind::Bill => Ok(RecurringKind::Bill),
        pb::RecurringKind::Subscription => Ok(RecurringKind::Subscription),
    }
}

const fn recurring_kind_wire(kind: RecurringKind) -> pb::RecurringKind {
    match kind {
        RecurringKind::Bill => pb::RecurringKind::Bill,
        RecurringKind::Subscription => pb::RecurringKind::Subscription,
    }
}

pub fn interval_unit(value: i32) -> Result<IntervalUnit, Error> {
    match pb::IntervalUnit::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::IntervalUnit::Unspecified => Err(Error::InvalidInput),
        pb::IntervalUnit::Day => Ok(IntervalUnit::Day),
        pb::IntervalUnit::Week => Ok(IntervalUnit::Week),
        pb::IntervalUnit::Month => Ok(IntervalUnit::Month),
        pb::IntervalUnit::Year => Ok(IntervalUnit::Year),
    }
}

const fn interval_unit_wire(unit: IntervalUnit) -> pb::IntervalUnit {
    match unit {
        IntervalUnit::Day => pb::IntervalUnit::Day,
        IntervalUnit::Week => pb::IntervalUnit::Week,
        IntervalUnit::Month => pb::IntervalUnit::Month,
        IntervalUnit::Year => pb::IntervalUnit::Year,
    }
}

/// The page token of a cursor: `<YYYY-MM-DD>.<uuid>`.
pub fn page_token(cursor: Option<Cursor>) -> String {
    cursor.map_or_else(String::new, |(day, id)| {
        format!("{}.{}", format_date(day), id.0)
    })
}

/// A page request; an empty token is the first page.
pub fn page(request: Option<&PageRequest>) -> Result<TransactionPage, Error> {
    let Some(request) = request else {
        return Ok(TransactionPage::default());
    };
    let after = if request.page_token.is_empty() {
        None
    } else {
        let (day, id) = request
            .page_token
            .split_once('.')
            .ok_or(Error::InvalidInput)?;
        Some((parse_date(day)?, TransactionId(uuid(id)?)))
    };
    Ok(TransactionPage {
        size: request.page_size,
        after,
    })
}

pub fn currency(row: CurrencyEntity) -> pb::Currency {
    pb::Currency {
        code: row.code.0,
        exponent: u32::try_from(row.exponent).unwrap_or(0),
        rate: row.rate.normalize().to_string(),
        is_base: row.is_base,
    }
}

pub fn category(row: CategoryEntity) -> pb::Category {
    pb::Category {
        id: row.id.0.to_string(),
        kind: category_kind_wire(row.kind).into(),
        parent_id: row.parent_id.map(|id| id.0.to_string()),
        name: row.name,
        icon: row.icon,
    }
}

pub fn account(view: AccountView) -> pb::Account {
    let row = view.row;
    pb::Account {
        id: row.id.0.to_string(),
        owner_id: row.owner_id.0.to_string(),
        owner_name: view.owner_name,
        name: row.name,
        kind: account_kind_wire(row.kind).into(),
        currency: row.currency.0,
        opening_balance: row.opening_balance,
        balance: row.balance,
        base_balance: view.base_balance,
        note: row.note,
        archived: row.archived_at.is_some(),
        created_at: Some(timestamp(row.created_at)),
        institution_id: row.institution_id.map(|id| id.0.to_string()),
        institution_name: row.institution_name,
    }
}

pub fn institution(view: InstitutionView) -> pb::Institution {
    pb::Institution {
        id: view.row.id.0.to_string(),
        owner_id: view.row.owner_id.0.to_string(),
        owner_name: view.owner_name,
        name: view.row.name,
    }
}

pub fn investment_kind(value: i32) -> Result<InvestmentKind, Error> {
    match pb::InvestmentKind::try_from(value).map_err(|_| Error::InvalidInput)? {
        pb::InvestmentKind::Unspecified => Err(Error::InvalidInput),
        pb::InvestmentKind::TermDeposit => Ok(InvestmentKind::TermDeposit),
        pb::InvestmentKind::NoticeDeposit => Ok(InvestmentKind::NoticeDeposit),
        pb::InvestmentKind::Bond => Ok(InvestmentKind::Bond),
    }
}

const fn investment_kind_wire(kind: InvestmentKind) -> pb::InvestmentKind {
    match kind {
        InvestmentKind::TermDeposit => pb::InvestmentKind::TermDeposit,
        InvestmentKind::NoticeDeposit => pb::InvestmentKind::NoticeDeposit,
        InvestmentKind::Bond => pb::InvestmentKind::Bond,
    }
}

pub fn investment(view: InvestmentView) -> pb::Investment {
    let terms = view.terms;
    let account = view.account;
    pb::Investment {
        account_id: account.id.0.to_string(),
        owner_id: account.owner_id.0.to_string(),
        owner_name: view.owner_name,
        name: account.name,
        institution_id: account.institution_id.map(|id| id.0.to_string()),
        institution_name: account.institution_name,
        currency: account.currency.0,
        balance: account.balance,
        kind: investment_kind_wire(terms.kind).into(),
        rate: terms.rate.normalize().to_string(),
        opened_on: format_date(terms.opened_on),
        payout_on: terms.payout_on.map(format_date),
        payout_amount: terms.payout_amount,
        min_hold_days: u32::try_from(terms.min_hold_days).unwrap_or(0),
        notice_days: u32::try_from(terms.notice_days).unwrap_or(0),
        payout_account_id: terms.payout_account_id.map(|id| id.0.to_string()),
        category_id: terms.category_id.map(|id| id.0.to_string()),
        auto_record: terms.auto_record,
        closed_on: terms.closed_on.map(format_date),
        accrued_interest: view.accrued_interest,
        payout_interest: view.payout_interest,
    }
}

/// A transaction, without what its access hides: someone else's public one
/// shows no account, transfer or recurring payment; a shared one its
/// account only; neither is editable.
pub fn transaction(view: TransactionView) -> pb::Transaction {
    let row = view.row;
    let full = view.access == Access::Reach;
    let with_account = view.access != Access::Public;
    pb::Transaction {
        id: row.id.0.to_string(),
        owner_id: row.owner_id.0.to_string(),
        owner_name: view.owner_name,
        account_id: with_account.then(|| row.account_id.0.to_string()),
        kind: transaction_kind_wire(row.kind).into(),
        amount: row.amount,
        currency: row.currency.0,
        transfer_account_id: row
            .transfer_account_id
            .filter(|_| full)
            .map(|id| id.0.to_string()),
        transfer_amount: row.transfer_amount.filter(|_| full),
        transfer_currency: row.transfer_currency.filter(|_| full).map(|code| code.0),
        category_id: row.category_id.map(|id| id.0.to_string()),
        occurred_on: format_date(row.occurred_on),
        payee: row.payee,
        note: row.note,
        public: row.public,
        recurring_payment_id: row
            .recurring_payment_id
            .filter(|_| full)
            .map(|id| id.0.to_string()),
        created_at: Some(timestamp(row.created_at)),
        editable: full,
    }
}

/// A recurring payment; someone else's public one shows no accounts and is
/// not editable.
pub fn recurring(view: RecurringView) -> pb::RecurringPayment {
    let row = view.row;
    let full = view.account_visible;
    pb::RecurringPayment {
        id: row.id.0.to_string(),
        owner_id: row.owner_id.0.to_string(),
        owner_name: view.owner_name,
        account_id: full.then(|| row.account_id.0.to_string()),
        kind: recurring_kind_wire(row.kind).into(),
        name: row.name,
        platform: row.platform,
        amount: row.amount,
        currency: row.currency.0,
        transfer_account_id: row
            .transfer_account_id
            .filter(|_| full)
            .map(|id| id.0.to_string()),
        category_id: row.category_id.map(|id| id.0.to_string()),
        public: row.public,
        auto_record: row.auto_record,
        interval_unit: interval_unit_wire(row.interval_unit).into(),
        interval_count: u32::try_from(row.interval_count).unwrap_or(1),
        next_due_on: row.next_due_on.map(format_date),
        end_on: row.end_on.map(format_date),
        note: row.note,
        editable: full,
    }
}

pub fn share_link(row: ShareLinkEntity) -> pb::ShareLink {
    let target = match (row.account_id, row.transaction_id) {
        (Some(account), _) => Some(pb::share_link::Target::AccountId(account.0.to_string())),
        (None, Some(transaction)) => Some(pb::share_link::Target::TransactionId(
            transaction.0.to_string(),
        )),
        (None, None) => None,
    };
    pb::ShareLink {
        id: row.id.to_string(),
        token: row.token,
        target,
        expires_at: row.expires_at.map(timestamp),
        created_at: Some(timestamp(row.created_at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::db::account::AccountId;
    use crate::entities::db::currency::CurrencyCode;
    use crate::entities::db::recurring_payment::RecurringPaymentId;
    use crate::entities::db::transaction::TransactionRow;
    use crate::utils::date::now_utc;
    use membership::entities::db::member::MemberId;

    fn transfer(access: Access) -> pb::Transaction {
        let row = TransactionRow {
            id: TransactionId(Uuid::now_v7()),
            owner_id: MemberId(Uuid::now_v7()),
            account_id: AccountId(Uuid::now_v7()),
            kind: TransactionKind::Transfer,
            amount: 100,
            transfer_account_id: Some(AccountId(Uuid::now_v7())),
            transfer_amount: Some(100),
            category_id: None,
            occurred_on: parse_date("2026-01-01").unwrap(),
            payee: String::new(),
            note: String::new(),
            public: false,
            recurring_payment_id: Some(RecurringPaymentId(Uuid::now_v7())),
            created_by: None,
            created_at: now_utc(),
            currency: CurrencyCode("JPY".into()),
            transfer_currency: Some(CurrencyCode("JPY".into())),
        };
        transaction(TransactionView {
            row,
            owner_name: "A".into(),
            access,
        })
    }

    #[test]
    fn a_transaction_within_reach_shows_everything() {
        let wire = transfer(Access::Reach);
        assert!(wire.account_id.is_some());
        assert!(wire.transfer_account_id.is_some());
        assert!(wire.transfer_amount.is_some());
        assert!(wire.transfer_currency.is_some());
        assert!(wire.recurring_payment_id.is_some());
        assert!(wire.editable);
    }

    #[test]
    fn a_public_transaction_hides_its_accounts() {
        let wire = transfer(Access::Public);
        assert_eq!(wire.account_id, None);
        assert_eq!(wire.transfer_account_id, None);
        assert_eq!(wire.transfer_amount, None);
        assert_eq!(wire.transfer_currency, None);
        assert_eq!(wire.recurring_payment_id, None);
        assert!(!wire.editable);
    }

    #[test]
    fn a_shared_transaction_shows_its_account_only() {
        let wire = transfer(Access::Shared);
        assert!(wire.account_id.is_some());
        assert_eq!(wire.transfer_account_id, None);
        assert_eq!(wire.recurring_payment_id, None);
        assert!(!wire.editable);
    }

    #[test]
    fn page_tokens_round_trip() {
        let cursor = (
            parse_date("2026-03-01").unwrap(),
            TransactionId(Uuid::now_v7()),
        );
        let token = page_token(Some(cursor));
        let request = PageRequest {
            page_size: 10,
            page_token: token,
        };
        let parsed = page(Some(&request)).unwrap();
        assert_eq!(parsed.after, Some(cursor));
        assert_eq!(parsed.size, 10);
        for bad in ["2026-03-01", "x.y", "2026-03-01.not-a-uuid"] {
            let request = PageRequest {
                page_size: 0,
                page_token: bad.into(),
            };
            assert!(page(Some(&request)).is_err(), "{bad}");
        }
    }
}
