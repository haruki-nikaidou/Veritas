//! Turns, end to end on a scripted model: an answer kept and shown, one
//! turn at a time, approvals, cancelling, another member's sessions, and
//! summarizing a long session.

mod common;

use common::env::{answer, env, results, script, usage};
use common::{member, pg};
use home_agent::entities::db::message::{AppendMessages, MessageKind, NewMessage};
use home_agent::entities::db::session::{FindSession, FinishTurn};
use home_agent::entities::redis::turn::{TURN_LOCK, TurnChunk};
use home_agent::error::Error;
use home_agent::services::session::{GetSession, MessageView, Notice, Part};
use home_agent::services::turn::{CancelTurn, DecideApproval, SendMessage, SubscribeTurn, TurnId};
use kanau::processor::Processor;
use rig::completion::Message;
use rig::test_utils::MockStreamEvent;
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::Ordering;
use time::macros::datetime;
use uuid::Uuid;

#[sqlx::test(migrations = "../../migrations")]
async fn a_message_is_answered_and_kept(pool: PgPool) {
    let env = env(pool, vec![answer("Hello there.")]).await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Say hello").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    assert_eq!(chunks.first(), Some(&TurnChunk::Started));
    assert!(chunks.contains(&TurnChunk::Text("Hello there.".into())));
    assert_eq!(chunks.last(), Some(&TurnChunk::Completed));
    env.settle(session.id).await;

    let guard = env.guard(env.root).await;
    let detail = env
        .sessions
        .process(GetSession {
            guard,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert_eq!(detail.session.title, "Say hello");
    assert_eq!(detail.session.context_tokens, 12);
    assert_eq!(detail.live_turn, None);
    match detail.messages.as_slice() {
        [
            MessageView::User { text, internal, .. },
            MessageView::Assistant { parts, .. },
        ] => {
            assert_eq!(text, "Say hello");
            assert!(!internal);
            assert_eq!(parts, &[Part::Text("Hello there.".into())]);
        }
        other => panic!("unexpected messages: {other:?}"),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_second_message_waits_for_the_running_turn(pool: PgPool) {
    let env = env(pool, vec![answer("unused")]).await;
    let session = env.session(env.root).await;
    // A turn holds the session's lock.
    let held = env
        .redis
        .process(TURN_LOCK.try_lock(session.id.0.as_bytes()))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        env.send(session.id, "Hello").await,
        Err(Error::Busy)
    ));
    env.redis.process(held.release()).await.unwrap();
    assert_eq!(env.model.request_count(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_destructive_call_waits_for_the_members_approval(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "try { fake.remove({ id: 1 }) } catch (e) { 'refused: ' + e.message }",
            ),
            answer("I asked you to approve the removal."),
            script(
                "c2",
                "fake.remove({ id: 1 }); \
                 try { fake.remove({ id: 1 }); 'ran twice' } catch (e) { 'asked again: ' + e.message }",
            ),
            answer("Removed."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Remove torrent 1").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let approval = chunks
        .iter()
        .find_map(|chunk| match chunk {
            TurnChunk::ApprovalRequested {
                approval_id,
                toolset,
                op,
                args_json,
            } => {
                assert_eq!((toolset.as_str(), op.as_str()), ("fake", "remove"));
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(args_json).unwrap(),
                    json!({ "id": 1 })
                );
                Some(*approval_id)
            }
            _ => None,
        })
        .expect("an approval request");
    assert!(results(&chunks)[0].contains("refused: approval required"));
    assert_eq!(env.removes.load(Ordering::SeqCst), 0);
    env.settle(session.id).await;

    let guard = env.guard(env.root).await;
    let detail = env
        .sessions
        .process(GetSession {
            guard,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert_eq!(detail.pending.len(), 1);
    assert_eq!(detail.pending[0].id, approval);

    let guard = env.guard(env.root).await;
    let turn = env
        .turns
        .process(DecideApproval {
            guard,
            session: session.id,
            approval,
            approve: true,
        })
        .await
        .unwrap();
    let chunks = env.chunks(session.id, turn).await;
    assert!(results(&chunks)[0].contains("asked again: approval required"));
    assert_eq!(env.removes.load(Ordering::SeqCst), 1);
    assert_eq!(chunks.last(), Some(&TurnChunk::Completed));
    env.settle(session.id).await;

    let guard = env.guard(env.root).await;
    let detail = env
        .sessions
        .process(GetSession {
            guard,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert_eq!(detail.pending.len(), 1);
    assert!(detail.messages.iter().any(|message| matches!(
        message,
        MessageView::User { internal: true, text, .. } if text.contains("approved fake.remove")
    )));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cancelled_turn_ends_with_a_notice(pool: PgPool) {
    let env = env(pool, vec![script("c1", "fake.wait()"), answer("unused")]).await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Wait").await.unwrap();
    let guard = env.guard(env.root).await;
    let mut subscription = env
        .turns
        .process(SubscribeTurn {
            guard,
            session: session.id,
            turn,
            from: 0,
        })
        .await
        .unwrap();
    // Cancel once the slow call is under way.
    loop {
        let chunk = subscription
            .next()
            .await
            .unwrap()
            .expect("the turn ended early");
        if matches!(chunk, TurnChunk::ToolCall { .. }) {
            break;
        }
    }
    let guard = env.guard(env.root).await;
    env.turns
        .process(CancelTurn {
            guard,
            session: session.id,
        })
        .await
        .unwrap();
    let chunks = env.chunks(session.id, turn).await;
    assert_eq!(chunks.last(), Some(&TurnChunk::Cancelled));
    env.settle(session.id).await;

    let guard = env.guard(env.root).await;
    let detail = env
        .sessions
        .process(GetSession {
            guard,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert!(matches!(
        detail.messages.last(),
        Some(MessageView::Notice {
            notice: Notice::Cancelled,
            ..
        })
    ));
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_members_session_is_not_found(pool: PgPool) {
    let env = env(pool, vec![answer("unused")]).await;
    let other = member(&env.pool, "other").await;
    env.provision(other).await;
    let session = env.session(other).await;
    let not_found = |error: &Error| matches!(error, Error::Internal(base::Error::NotFound));

    let sent = env.send(session.id, "Hello").await;
    assert!(not_found(&sent.unwrap_err()));
    let guard = env.guard(env.root).await;
    let detail = env
        .sessions
        .process(GetSession {
            guard,
            id: session.id,
            before_seq: None,
        })
        .await;
    assert!(not_found(&detail.unwrap_err()));
    let guard = env.guard(env.root).await;
    let subscribed = env
        .turns
        .process(SubscribeTurn {
            guard,
            session: session.id,
            turn: TurnId(Uuid::now_v7()),
            from: 0,
        })
        .await;
    assert!(not_found(&subscribed.err().unwrap()));
    let guard = env.guard(env.root).await;
    let sent = env
        .turns
        .process(SendMessage {
            guard,
            session: session.id,
            text: "Hi".into(),
            attachments: vec!["/session/uploads/x".into()],
        })
        .await;
    assert!(not_found(&sent.unwrap_err()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_long_session_is_summarized_before_its_next_turn(pool: PgPool) {
    let env = env(
        pool,
        vec![
            vec![
                MockStreamEvent::text("Goal: tidy the NAS."),
                MockStreamEvent::final_response(usage(100, 10)),
            ],
            answer("Still on it."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let db = pg(&env.pool);
    // An old turn far over the 8 000 tokens kept, then a short one.
    for (text, reply) in [
        ("Tidy the NAS.", "x".repeat(40_000)),
        ("And?", "Ok.".to_owned()),
    ] {
        let content = |message: Message| Some(serde_json::to_value(message).unwrap());
        db.process(AppendMessages {
            session: session.id,
            turn: Uuid::now_v7(),
            rows: vec![
                NewMessage {
                    id: Uuid::now_v7(),
                    kind: MessageKind::User,
                    content: content(Message::user(text)),
                    display: Some(json!({ "text": text })),
                },
                NewMessage {
                    id: Uuid::now_v7(),
                    kind: MessageKind::Assistant,
                    content: content(Message::assistant(reply)),
                    display: None,
                },
            ],
        })
        .await
        .unwrap();
    }
    db.process(FinishTurn {
        id: session.id,
        context_tokens: 60_000,
        at: datetime!(2026-12-20 10:00),
    })
    .await
    .unwrap();

    let turn = env.send(session.id, "What was the goal?").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    assert!(chunks.contains(&TurnChunk::Compacted));
    assert_eq!(chunks.last(), Some(&TurnChunk::Completed));
    env.settle(session.id).await;
    let stored = db
        .process(FindSession {
            id: session.id,
            member: env.root,
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.summary.as_deref(), Some("Goal: tidy the NAS."));
    assert_eq!(stored.summary_through_seq, 2);
    // The turn's model call read the summary, not the old turn.
    let request = format!("{:?}", env.model.requests().last().unwrap());
    assert!(request.contains("Goal: tidy the NAS."));
    assert!(!request.contains(&"x".repeat(1000)));
}
