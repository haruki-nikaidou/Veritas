//! Grants: what a token redeems for, and what it refuses.

mod common;

use common::{publisher, redis};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::error::Error;
use service_storage::scope::Scope;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, IssueGrant, RedeemGrant};
use service_storage::utils::key::ObjectKey;
use uuid::Uuid;

struct Media;

impl Scope for Media {
    const NAME: &'static str = "test_media";
}

async fn grants() -> GrantService {
    GrantService::new(redis().await, publisher().await)
}

#[tokio::test]
async fn a_grant_is_redeemed_for_what_it_allows() {
    let grants = grants().await;
    let alice = MemberId(Uuid::now_v7());

    let file = grants
        .process(IssueGrant::<Media>::file(
            alice,
            &ObjectKey::parse("disc/a.m2ts").unwrap(),
            GrantAccess::Read,
            "home_agent:a:b".into(),
        ))
        .await
        .unwrap();
    assert!(file.starts_with("grt_"));
    let redeemed = grants
        .process(RedeemGrant {
            grant: Grant::Token(file.clone()),
            access: GrantAccess::Read,
        })
        .await
        .unwrap();
    assert_eq!(redeemed.label, "home_agent:a:b");
    assert_eq!(redeemed.location.member, alice);
    assert_eq!(redeemed.location.scope, "test_media");
    assert_eq!(redeemed.location.base, "disc/a.m2ts");
    assert!(!redeemed.location.directory);
    // Any number of times until it expires.
    assert!(
        grants
            .process(RedeemGrant {
                grant: Grant::Token(file),
                access: GrantAccess::Read,
            })
            .await
            .is_ok()
    );

    let dir = grants
        .process(IssueGrant::<Media>::directory(
            alice,
            "out/".into(),
            GrantAccess::Write,
            String::new(),
        ))
        .await
        .unwrap();
    let redeemed = grants
        .process(RedeemGrant {
            grant: Grant::Token(dir),
            access: GrantAccess::Write,
        })
        .await
        .unwrap();
    assert_eq!(redeemed.location.base, "out/");
    assert!(redeemed.location.directory);

    let malformed = grants
        .process(IssueGrant::<Media>::directory(
            alice,
            "out".into(),
            GrantAccess::Write,
            String::new(),
        ))
        .await;
    assert!(matches!(
        malformed,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
}

#[tokio::test]
async fn a_read_grant_does_not_write() {
    let grants = grants().await;
    let token = grants
        .process(IssueGrant::<Media>::directory(
            MemberId(Uuid::now_v7()),
            String::new(),
            GrantAccess::Read,
            String::new(),
        ))
        .await
        .unwrap();
    let redeemed = grants
        .process(RedeemGrant {
            grant: Grant::Token(token),
            access: GrantAccess::Write,
        })
        .await;
    assert!(matches!(redeemed, Err(Error::GrantInvalid)));
}

#[tokio::test]
async fn an_unknown_token_is_refused() {
    let grants = grants().await;
    for token in ["grt_unknown", "inv_x", ""] {
        let redeemed = grants
            .process(RedeemGrant {
                grant: Grant::Token(token.into()),
                access: GrantAccess::Read,
            })
            .await;
        assert!(matches!(redeemed, Err(Error::GrantInvalid)), "{token:?}");
    }
}
