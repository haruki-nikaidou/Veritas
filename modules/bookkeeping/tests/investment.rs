//! Investments: opening one and paying it out move the money once, a
//! notice takes part of a notice deposit, due maturities record
//! themselves; and institutions: names per institution, and deleting one.

mod common;

use bookkeeping::entities::db::account::{
    AccountId, AccountKind, FindAccount, ListAccountBalances,
};
use bookkeeping::entities::db::currency::CurrencyCode;
use bookkeeping::entities::db::investment::InvestmentKind;
use bookkeeping::entities::db::transaction::ListTransactions;
use bookkeeping::error::Error;
use bookkeeping::services::account::{AccountService, CreateAccount};
use bookkeeping::services::institution::{
    CreateInstitution, DeleteInstitution, InstitutionService,
};
use bookkeeping::services::investment::{
    CancelNotice, CreateInvestment, GetInvestment, GiveNotice, InvestmentService, ListInvestments,
    RecordDue, RecordPayout, TermsInput,
};
use bookkeeping::services::{Reach, widest_reach};
use common::{
    account, caller, currency, day, grant, member, pg, read_only, redis, sync_permissions,
};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use rust_decimal::Decimal;
use sqlx::PgPool;

/// What a test works with: the services, and members' reach.
struct Books {
    pool: PgPool,
    resolver: PermissionResolver,
    accounts: AccountService,
    institutions: InstitutionService,
    investments: InvestmentService,
}

impl Books {
    async fn new(pool: &PgPool) -> Self {
        let redis = redis().await;
        sync_permissions(pool, redis.clone()).await;
        currency(pool, "JPY", 0, "1").await;
        let directory = MembershipQueryService::new(read_only(pool));
        Self {
            pool: pool.clone(),
            resolver: PermissionResolver::new(read_only(pool), redis),
            accounts: AccountService::new(pg(pool), directory.clone()),
            institutions: InstitutionService::new(pg(pool), directory.clone()),
            investments: InvestmentService::new(pg(pool), directory),
        }
    }

    /// A member holding `bookkeeping.base`.
    async fn member(&self, username: &str) -> MemberId {
        let id = member(&self.pool, username).await;
        grant(&self.pool, id, &["bookkeeping.base"]).await;
        id
    }

    async fn reach(&self, member: MemberId) -> Reach {
        widest_reach(&self.resolver, caller(member)).await.unwrap()
    }

    async fn balance(&self, id: AccountId) -> i64 {
        pg(&self.pool)
            .process(ListAccountBalances {
                id: Some(id),
                owner: None,
                include_archived: true,
            })
            .await
            .unwrap()
            .remove(0)
            .balance
    }

    async fn transactions(&self) -> usize {
        pg(&self.pool)
            .process(ListTransactions {
                viewer: None,
                owner: None,
                account: None,
                category: None,
                kind: None,
                from: None,
                to: None,
                public_only: false,
                after: None,
                limit: 1_000,
            })
            .await
            .unwrap()
            .len()
    }

    /// A deposit of `principal` at 1% opened on 2026-01-01 by `owner`, out
    /// of `funding` if given.
    async fn open(
        &self,
        owner: MemberId,
        name: &str,
        kind: InvestmentKind,
        principal: i64,
        funding: Option<AccountId>,
        terms: TermsInput,
    ) -> AccountId {
        self.investments
            .process(CreateInvestment {
                reach: self.reach(owner).await,
                name: name.into(),
                institution: None,
                kind,
                currency: CurrencyCode("JPY".into()),
                principal,
                funding_account: funding,
                terms,
                note: String::new(),
            })
            .await
            .unwrap()
            .account
            .id
    }
}

/// The terms of a deposit at 1% opened on 2026-01-01.
fn terms(matures_on: Option<&str>, payout_account: Option<AccountId>) -> TermsInput {
    TermsInput {
        rate: Decimal::ONE,
        opened_on: day("2026-01-01"),
        matures_on: matures_on.map(day),
        min_hold_days: 0,
        notice_days: 0,
        payout_account,
        category: None,
        auto_record: false,
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_term_deposit_takes_its_principal_and_pays_it_back_once(pool: PgPool) {
    let books = Books::new(&pool).await;
    let alice = books.member("alice").await;
    let bank = account(&pool, alice, "Bank", "JPY", 1_000_000).await;

    let deposit = books
        .open(
            alice,
            "One year",
            InvestmentKind::TermDeposit,
            500_000,
            Some(bank),
            terms(Some("2027-01-01"), Some(bank)),
        )
        .await;
    assert_eq!(books.balance(bank).await, 500_000);
    assert_eq!(books.balance(deposit).await, 500_000);
    let view = books
        .investments
        .process(GetInvestment {
            reach: books.reach(alice).await,
            account: deposit,
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(view.account.kind, AccountKind::Investment);
    assert_eq!(view.payout_interest, Some(5_000));

    let payout = |reach| RecordPayout {
        reach,
        account: deposit,
        payout_on: day("2027-01-01"),
        interest: None,
        occurred_on: day("2027-01-01"),
        payout_account: None,
    };
    let paid = books
        .investments
        .process(payout(books.reach(alice).await))
        .await
        .unwrap();
    assert_eq!(paid.terms.closed_on, Some(day("2027-01-01")));
    assert!(paid.account.archived_at.is_some());
    assert_eq!(paid.account.balance, 0);
    assert_eq!(books.balance(bank).await, 1_005_000);
    // The principal in, the interest, and everything out.
    assert_eq!(books.transactions().await, 3);

    let again = books
        .investments
        .process(payout(books.reach(alice).await))
        .await;
    assert!(matches!(again, Err(Error::PayoutNotDue)));
    assert_eq!(books.transactions().await, 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_failed_opening_stores_nothing(pool: PgPool) {
    let books = Books::new(&pool).await;
    let alice = books.member("alice").await;
    let bob = books.member("bob").await;
    let bank = account(&pool, alice, "Bank", "JPY", 1_000_000).await;
    let bobs = account(&pool, bob, "Bank", "JPY", 0).await;

    // The name is taken by an account at no institution.
    let taken = books
        .investments
        .process(CreateInvestment {
            reach: books.reach(alice).await,
            name: "bank".into(),
            institution: None,
            kind: InvestmentKind::TermDeposit,
            currency: CurrencyCode("JPY".into()),
            principal: 500_000,
            funding_account: Some(bank),
            terms: terms(Some("2027-01-01"), None),
            note: String::new(),
        })
        .await;
    assert!(matches!(taken, Err(Error::NameTaken)));
    // Another member's account cannot take the payout.
    let foreign = books
        .investments
        .process(CreateInvestment {
            reach: books.reach(alice).await,
            name: "One year".into(),
            institution: None,
            kind: InvestmentKind::TermDeposit,
            currency: CurrencyCode("JPY".into()),
            principal: 500_000,
            funding_account: Some(bank),
            terms: terms(Some("2027-01-01"), Some(bobs)),
            note: String::new(),
        })
        .await;
    assert!(matches!(
        foreign,
        Err(Error::Internal(base::Error::InvalidInput))
    ));

    assert_eq!(books.balance(bank).await, 1_000_000);
    assert_eq!(books.transactions().await, 0);
    let listed = books
        .investments
        .process(ListInvestments {
            reach: books.reach(alice).await,
            include_closed: true,
        })
        .await
        .unwrap();
    assert!(listed.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_notice_takes_part_of_a_notice_deposit(pool: PgPool) {
    let books = Books::new(&pool).await;
    let alice = books.member("alice").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let deposit = books
        .open(
            alice,
            "Notice",
            InvestmentKind::NoticeDeposit,
            1_000_000,
            None,
            TermsInput {
                min_hold_days: 7,
                notice_days: 2,
                ..terms(None, None)
            },
        )
        .await;
    assert_eq!(books.balance(deposit).await, 1_000_000);

    let notice = |reach, notice_on: &str, amount| GiveNotice {
        reach,
        account: deposit,
        notice_on: day(notice_on),
        amount,
    };
    // Everything is not a part.
    let all = books
        .investments
        .process(notice(
            books.reach(alice).await,
            "2026-01-02",
            Some(1_000_000),
        ))
        .await;
    assert!(matches!(
        all,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
    // The holding period decides: seven days from the opening.
    let noticed = books
        .investments
        .process(notice(
            books.reach(alice).await,
            "2026-01-02",
            Some(400_000),
        ))
        .await
        .unwrap();
    assert_eq!(noticed.terms.payout_on, Some(day("2026-01-08")));
    assert_eq!(noticed.terms.payout_amount, Some(400_000));

    let paid = books
        .investments
        .process(RecordPayout {
            reach: books.reach(alice).await,
            account: deposit,
            payout_on: day("2026-01-08"),
            interest: Some(77),
            occurred_on: day("2026-01-08"),
            payout_account: Some(bank),
        })
        .await
        .unwrap();
    assert_eq!(paid.account.balance, 600_000);
    assert_eq!(paid.terms.payout_on, None);
    assert_eq!(paid.terms.closed_on, None);
    assert!(paid.account.archived_at.is_none());
    assert_eq!(books.balance(bank).await, 400_077);

    // The rest, then not after all.
    let rest = books
        .investments
        .process(notice(books.reach(alice).await, "2026-03-01", None))
        .await
        .unwrap();
    assert_eq!(rest.terms.payout_on, Some(day("2026-03-03")));
    assert_eq!(rest.terms.payout_amount, None);
    let cancelled = books
        .investments
        .process(CancelNotice {
            reach: books.reach(alice).await,
            account: deposit,
        })
        .await
        .unwrap();
    assert_eq!(cancelled.terms.payout_on, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn due_maturities_record_themselves_once(pool: PgPool) {
    let books = Books::new(&pool).await;
    let alice = books.member("alice").await;
    let bank = account(&pool, alice, "Bank", "JPY", 0).await;
    let auto = |matures_on, payout_account| TermsInput {
        auto_record: true,
        ..terms(Some(matures_on), payout_account)
    };
    let kind = InvestmentKind::TermDeposit;
    let due = books
        .open(
            alice,
            "Due",
            kind,
            365_000,
            None,
            auto("2026-12-31", Some(bank)),
        )
        .await;
    let later = books
        .open(
            alice,
            "Later",
            kind,
            1_000,
            None,
            auto("2027-06-01", Some(bank)),
        )
        .await;
    let by_hand = books
        .open(
            alice,
            "By hand",
            kind,
            1_000,
            None,
            terms(Some("2026-12-31"), Some(bank)),
        )
        .await;

    let today = day("2027-01-01");
    assert_eq!(
        books
            .investments
            .process(RecordDue { today })
            .await
            .unwrap(),
        1
    );
    // 364 days at 1%.
    assert_eq!(books.balance(bank).await, 365_000 + 3_640);
    assert_eq!(books.balance(due).await, 0);
    assert_eq!(books.balance(later).await, 1_000);
    assert_eq!(books.balance(by_hand).await, 1_000);
    assert_eq!(
        books
            .investments
            .process(RecordDue { today })
            .await
            .unwrap(),
        0
    );
    assert_eq!(books.transactions().await, 2);

    // Open ones with a payout date first, by date; closed ones last.
    let listed = books
        .investments
        .process(ListInvestments {
            reach: books.reach(alice).await,
            include_closed: true,
        })
        .await
        .unwrap();
    let names: Vec<_> = listed
        .iter()
        .map(|view| view.account.name.as_str())
        .collect();
    assert_eq!(names, ["By hand", "Later", "Due"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn names_are_per_institution_and_deleting_one_keeps_its_accounts(pool: PgPool) {
    let books = Books::new(&pool).await;
    let alice = books.member("alice").await;
    let mut banks = Vec::new();
    for name in ["First", "Second"] {
        let view = books
            .institutions
            .process(CreateInstitution {
                reach: books.reach(alice).await,
                owner: None,
                name: name.into(),
            })
            .await
            .unwrap();
        banks.push(view.row.id);
    }
    let open = |reach, institution| CreateAccount {
        reach,
        owner: None,
        name: "USD".into(),
        kind: AccountKind::Bank,
        currency: CurrencyCode("JPY".into()),
        opening_balance: 0,
        note: String::new(),
        institution,
    };
    let mut accounts = Vec::new();
    for bank in &banks {
        let view = books
            .accounts
            .process(open(books.reach(alice).await, Some(*bank)))
            .await
            .unwrap();
        accounts.push(view.row.id);
    }
    let twice = books
        .accounts
        .process(open(books.reach(alice).await, Some(banks[0])))
        .await;
    assert!(matches!(twice, Err(Error::NameTaken)));

    let delete = |reach, id| DeleteInstitution { reach, id };
    books
        .institutions
        .process(delete(books.reach(alice).await, banks[0]))
        .await
        .unwrap();
    let freed = pg(&pool)
        .process(FindAccount { id: accounts[0] })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(freed.institution_id, None);

    // The second's "USD" would now meet the first's among those at none.
    let clash = books
        .institutions
        .process(delete(books.reach(alice).await, banks[1]))
        .await;
    assert!(matches!(clash, Err(Error::NameTaken)));
    let kept = pg(&pool)
        .process(FindAccount { id: accounts[1] })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.institution_id, Some(banks[1]));

    // A purged member's institutions and accounts go together.
    sqlx::query(r#"DELETE FROM "membership"."subject" WHERE "id" = $1"#)
        .bind(alice.0)
        .execute(&pool)
        .await
        .unwrap();
    let gone = pg(&pool)
        .process(FindAccount { id: accounts[1] })
        .await
        .unwrap();
    assert!(gone.is_none());
}
