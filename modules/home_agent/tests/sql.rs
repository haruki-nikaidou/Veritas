//! The non-simple message, approval and preference queries: numbering
//! appended messages, an approval asked for once and used once, and
//! preferences replaced whole.

mod common;

use common::{member, pg, session};
use home_agent::entities::db::approval::{
    ApprovalState, ConsumeApproval, DecideApproval, RequestApproval,
};
use home_agent::entities::db::message::{AppendMessages, ListHistory, MessageKind, NewMessage};
use home_agent::entities::db::preference::{FindPreference, UpsertPreference};
use home_agent::entities::db::session::ReasoningLevel;
use kanau::processor::Processor;
use serde_json::json;
use sqlx::PgPool;
use time::macros::datetime;
use uuid::Uuid;

fn user(text: &str) -> NewMessage {
    NewMessage {
        id: Uuid::now_v7(),
        kind: MessageKind::User,
        content: Some(json!({ "text": text })),
        display: None,
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn appended_batches_are_numbered_without_gaps(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let session = session(&pool, alice).await;
    let first = db
        .process(AppendMessages {
            session: session.id,
            turn: Uuid::now_v7(),
            rows: vec![user("a"), user("b")],
        })
        .await
        .unwrap();
    let notice = NewMessage {
        id: Uuid::now_v7(),
        kind: MessageKind::Notice,
        content: None,
        display: Some(json!({ "notice": "cancelled" })),
    };
    let second = db
        .process(AppendMessages {
            session: session.id,
            turn: Uuid::now_v7(),
            rows: vec![user("c"), notice],
        })
        .await
        .unwrap();
    assert_eq!((first, second), (Some(1), Some(3)));
    let history = db
        .process(ListHistory {
            session: session.id,
            after_seq: 1,
        })
        .await
        .unwrap();
    let seqs: Vec<(i64, MessageKind)> = history.iter().map(|row| (row.seq, row.kind)).collect();
    assert_eq!(
        seqs,
        [
            (2, MessageKind::User),
            (3, MessageKind::User),
            (4, MessageKind::Notice)
        ]
    );
    assert_eq!(history[2].content, None);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_repeated_request_is_one_approval_used_once(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let session = session(&pool, alice).await;
    let request = |id| RequestApproval {
        id,
        session: session.id,
        toolset: "torrents".into(),
        op: "remove".into(),
        args: json!({ "ids": ["a"], "delete_files": false }),
    };
    let asked = db.process(request(Uuid::now_v7())).await.unwrap();
    // The same arguments in another key order are the same request.
    let again = db
        .process(RequestApproval {
            args: json!({ "delete_files": false, "ids": ["a"] }),
            ..request(Uuid::now_v7())
        })
        .await
        .unwrap();
    assert_eq!(asked, again);

    let consume = |args| ConsumeApproval {
        session: session.id,
        toolset: "torrents".into(),
        op: "remove".into(),
        args,
    };
    let args = json!({ "ids": ["a"], "delete_files": false });
    // Pending is not approved.
    assert!(!db.process(consume(args.clone())).await.unwrap());
    db.process(DecideApproval {
        id: asked,
        session: session.id,
        state: ApprovalState::Approved,
        at: datetime!(2026-12-20 10:00),
    })
    .await
    .unwrap()
    .unwrap();
    // Other arguments do not use it.
    assert!(
        !db.process(consume(json!({ "ids": ["b"], "delete_files": false })))
            .await
            .unwrap()
    );
    assert!(db.process(consume(args.clone())).await.unwrap());
    assert!(!db.process(consume(args)).await.unwrap());
    // Decided once: a second answer finds nothing pending.
    let decided_again = db
        .process(DecideApproval {
            id: asked,
            session: session.id,
            state: ApprovalState::Denied,
            at: datetime!(2026-12-20 10:01),
        })
        .await
        .unwrap();
    assert!(decided_again.is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn preferences_are_replaced_whole_per_member(pool: PgPool) {
    let db = pg(&pool);
    let alice = member(&pool, "alice").await;
    let bob = member(&pool, "bob").await;
    for (member, reasoning) in [(alice, Some(ReasoningLevel::High)), (bob, None)] {
        db.process(UpsertPreference {
            member,
            model: None,
            reasoning,
            at: datetime!(2026-12-20 10:00),
        })
        .await
        .unwrap();
    }
    let replaced = db
        .process(UpsertPreference {
            member: alice,
            model: None,
            reasoning: None,
            at: datetime!(2026-12-20 11:00),
        })
        .await
        .unwrap();
    assert_eq!(replaced.reasoning, None);
    assert_eq!(replaced.updated_at, datetime!(2026-12-20 11:00));
    let bobs = db.process(FindPreference { member: bob }).await.unwrap();
    assert_eq!(
        bobs.map(|row| row.updated_at),
        Some(datetime!(2026-12-20 10:00))
    );
}
