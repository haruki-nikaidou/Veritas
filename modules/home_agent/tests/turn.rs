//! Turns, end to end on a scripted model: an answer kept and shown, one
//! turn at a time, approvals, cancelling, another member's sessions, and
//! summarizing a long session.

mod common;

use common::env::{Env, answer, env, results, say_then_script, script, usage};
use common::{member, pg};
use home_agent::entities::db::message::{AppendMessages, MessageKind, NewMessage};
use home_agent::entities::db::session::{FindSession, FinishTurn, SessionId};
use home_agent::entities::db::turn::StartTurn;
use home_agent::entities::redis::turn::{TURN_LOCK, TurnChunk};
use home_agent::error::Error;
use home_agent::services::session::{
    GetSession, MessageView, Notice, Part, RegenerateTitle, ToolOutput,
};
use home_agent::services::turn::{CancelTurn, DecideApproval, SendMessage, SubscribeTurn, TurnId};
use kanau::processor::Processor;
use rig::completion::Message;
use rig::test_utils::MockStreamEvent;
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::Ordering;
use std::time::Duration;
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
    assert_eq!(detail.session.total_tokens, 12);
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
                "try { await fake.remove({ id: 1 }) } catch (e) { 'refused: ' + e.message }",
            ),
            answer("I asked you to approve the removal."),
            // The session's title.
            answer("Removing torrent 1"),
            script(
                "c2",
                "await fake.remove({ id: 1 }); \
                 try { await fake.remove({ id: 1 }); 'ran twice' } \
                 catch (e) { 'asked again: ' + e.message }",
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

/// The session's newest messages, as the web app shows them.
async fn messages(env: &Env, session: SessionId) -> Vec<MessageView> {
    let guard = env.guard(env.root).await;
    env.sessions
        .process(GetSession {
            guard,
            id: session,
            before_seq: None,
        })
        .await
        .unwrap()
        .messages
}

/// Stop `turn` once its script is in `fake.wait`, and wait for its end.
async fn cancel_while_waiting(env: &Env, session: SessionId, turn: TurnId) {
    tokio::time::timeout(Duration::from_secs(30), env.waiting.notified())
        .await
        .expect("the script never waited");
    let guard = env.guard(env.root).await;
    env.turns
        .process(CancelTurn { guard, session })
        .await
        .unwrap();
    let chunks = env.chunks(session, turn).await;
    assert_eq!(chunks.last(), Some(&TurnChunk::Cancelled));
    env.settle(session).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_turn_stopped_while_a_script_runs_keeps_its_text(pool: PgPool) {
    let env = env(
        pool,
        vec![
            say_then_script("Waiting.", "c1", "await fake.wait()"),
            answer("unused"),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Wait").await.unwrap();
    cancel_while_waiting(&env, session.id, turn).await;

    // The text before the call is kept, cut off; the call that was running
    // is not, but the notice names what it started.
    match messages(&env, session.id).await.as_slice() {
        [
            MessageView::User { text, .. },
            MessageView::Assistant { parts, stopped, .. },
            MessageView::Notice {
                notice: Notice::Cancelled,
                attempted,
                ..
            },
        ] => {
            assert_eq!(text, "Wait");
            assert_eq!(parts, &[Part::Text("Waiting.".into())]);
            assert!(stopped);
            assert_eq!(attempted, &["fake.wait".to_owned()]);
        }
        other => panic!("unexpected messages: {other:?}"),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_stopped_turn_keeps_what_it_did_for_the_next_one(pool: PgPool) {
    let env = env(
        pool,
        vec![
            say_then_script("Checking.", "c1", "await fake.ping()"),
            say_then_script("Now waiting.", "c2", "await fake.wait() // slow"),
            answer("I pinged, then waited."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Ping, then wait").await.unwrap();
    cancel_while_waiting(&env, session.id, turn).await;

    match messages(&env, session.id).await.as_slice() {
        [
            MessageView::User { .. },
            MessageView::Assistant {
                parts: settled,
                stopped: false,
                ..
            },
            MessageView::Assistant {
                parts: cut,
                stopped: true,
                ..
            },
            MessageView::Notice {
                notice: Notice::Cancelled,
                attempted,
                ..
            },
        ] => {
            match settled.as_slice() {
                [
                    Part::Text(text),
                    Part::ToolCall {
                        result: Some(ToolOutput { output, is_error }),
                        ..
                    },
                ] => {
                    assert_eq!(text, "Checking.");
                    assert!(output.contains("pong"));
                    assert!(!is_error);
                }
                other => panic!("unexpected settled batch: {other:?}"),
            }
            assert_eq!(cut, &[Part::Text("Now waiting.".into())]);
            // Only the dropped batch's operations, not the settled one's.
            assert_eq!(attempted, &["fake.wait".to_owned()]);
        }
        other => panic!("unexpected messages: {other:?}"),
    }

    // The next turn's model reads what the stopped one did.
    let turn = env.send(session.id, "What did you do?").await.unwrap();
    assert_eq!(
        env.chunks(session.id, turn).await.last(),
        Some(&TurnChunk::Completed)
    );
    env.settle(session.id).await;
    let request = format!("{:?}", env.model.requests().last().unwrap().chat_history);
    assert!(request.contains("Checking."));
    assert!(request.contains("pong"));
    assert!(request.contains("Now waiting."));
    assert!(
        !request.contains("// slow"),
        "the dropped call is not replayed"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_turn_whose_process_stopped_ends_as_interrupted(pool: PgPool) {
    let env = env(pool, vec![answer("Back.")]).await;
    let session = env.session(env.root).await;
    let db = pg(&env.pool);
    let id = session.id;
    // A turn left running with its message by a process that stopped.
    let dead = |text: &'static str| {
        let db = db.clone();
        async move {
            let turn = Uuid::now_v7();
            db.process(StartTurn {
                id: turn,
                session: id,
                sign_in: Uuid::now_v7(),
                at: datetime!(2026-12-20 10:00),
            })
            .await
            .unwrap();
            db.process(AppendMessages {
                session: id,
                turn,
                rows: vec![NewMessage {
                    id: Uuid::now_v7(),
                    kind: MessageKind::User,
                    content: Some(serde_json::to_value(Message::user(text)).unwrap()),
                    display: Some(json!({ "text": text })),
                }],
            })
            .await
            .unwrap();
        }
    };
    let interrupted = |view: &MessageView| {
        matches!(
            view,
            MessageView::Notice {
                notice: Notice::Interrupted,
                ..
            }
        )
    };
    dead("first").await;

    // While a turn holds the lock, the running turn may be its own.
    let held = env
        .redis
        .process(TURN_LOCK.try_lock(session.id.0.as_bytes()))
        .await
        .unwrap()
        .unwrap();
    assert!(!messages(&env, session.id).await.iter().any(interrupted));
    env.redis.process(held.release()).await.unwrap();

    // Loading the session ends it.
    let shown = messages(&env, session.id).await;
    assert!(matches!(
        shown.as_slice(),
        [MessageView::User { .. }, last] if interrupted(last)
    ));

    // So does the next turn, before its own message.
    dead("second").await;
    let turn = env.send(session.id, "third").await.unwrap();
    assert_eq!(
        env.chunks(session.id, turn).await.last(),
        Some(&TurnChunk::Completed)
    );
    env.settle(session.id).await;
    let shown = messages(&env, session.id).await;
    let kinds: Vec<&str> = shown
        .iter()
        .map(|view| match view {
            MessageView::User { .. } => "user",
            MessageView::Assistant { .. } => "assistant",
            view if interrupted(view) => "interrupted",
            MessageView::Notice { .. } => "notice",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "user",
            "interrupted",
            "user",
            "interrupted",
            "user",
            "assistant"
        ]
    );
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
    // The summary's model call counts, beside the turn's.
    assert_eq!(stored.total_tokens, 110 + 12);
    // The turn's model call, after the summary's, read the summary, not
    // the old turn.
    let request = format!("{:?}", env.model.requests()[1]);
    assert!(request.contains("Goal: tidy the NAS."));
    assert!(!request.contains(&"x".repeat(1000)));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_first_reply_titles_the_session(pool: PgPool) {
    let env = env(
        pool,
        vec![
            answer("Hello there."),
            answer("\"Greeting the agent.\""),
            answer("Hi again."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Say hello").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    assert_eq!(
        &chunks[chunks.len() - 2..],
        [
            TurnChunk::Completed,
            TurnChunk::Titled("Greeting the agent".into())
        ]
    );
    // The titling call read the first exchange.
    let request = format!("{:?}", env.model.requests()[1]);
    assert!(request.contains("Member: Say hello"));
    assert!(request.contains("Assistant: Hello there."));

    // Later replies leave the title as it is.
    let turn = env.send(session.id, "Again").await.unwrap();
    assert_eq!(
        env.chunks(session.id, turn).await.last(),
        Some(&TurnChunk::Completed)
    );
    let stored = pg(&env.pool)
        .process(FindSession {
            id: session.id,
            member: env.root,
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.title, "Greeting the agent");
    // Two replies and a title.
    assert_eq!(stored.total_tokens, 3 * 12);
    assert_eq!(env.model.request_count(), 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_title_is_written_again_from_the_whole_conversation(pool: PgPool) {
    let env = env(
        pool,
        vec![
            answer("Hello there."),
            answer("Greeting"),
            answer("The shares are tidy."),
            answer("Title: Tidying the NAS"),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    for text in ["Say hello", "Tidy the NAS shares"] {
        let turn = env.send(session.id, text).await.unwrap();
        env.chunks(session.id, turn).await;
    }
    let guard = env.guard(env.root).await;
    let titled = env
        .sessions
        .process(RegenerateTitle {
            guard,
            id: session.id,
        })
        .await
        .unwrap();
    assert_eq!(titled.title, "Tidying the NAS");
    // Two replies and two titles.
    assert_eq!(titled.total_tokens, 4 * 12);
    let request = format!("{:?}", env.model.requests().last().unwrap());
    assert!(request.contains("Member: Say hello"));
    assert!(request.contains("Member: Tidy the NAS shares"));
    assert!(request.contains("Assistant: The shares are tidy."));

    // A session with nothing said has nothing to title.
    let empty = env.session(env.root).await;
    let guard = env.guard(env.root).await;
    let refused = env
        .sessions
        .process(RegenerateTitle {
            guard,
            id: empty.id,
        })
        .await;
    assert!(matches!(
        refused,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_shown_picture_is_seen_in_its_reply_and_not_kept(pool: PgPool) {
    // A GIF of one white pixel.
    let show = "const gif = new FileVFD('/session/dot.gif'); \
                await gif.write(new Uint8Array([71, 73, 70, 56, 57, 97, 1, 0, 1, 0, 128, 0, 0, 255, \
                255, 255, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 68, 1, 0, 59])); \
                await show('dot', gif)";
    let env = env(
        pool,
        vec![
            script("c1", show),
            answer("A white dot."),
            answer("A dot"),
            answer("As I said, a dot."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env
        .send(session.id, "What is in the picture?")
        .await
        .unwrap();
    let output = results(&env.chunks(session.id, turn).await)[0].clone();
    assert!(
        output.contains(r#""pictures":[{"name":"dot","path":"/session/dot.gif"}]"#),
        "{output}"
    );
    env.settle(session.id).await;
    let history = |index: usize| format!("{:?}", env.model.requests()[index].chat_history);
    assert!(history(1).contains("Base64(\"R0lGODlh"), "{}", history(1));

    let turn = env.send(session.id, "Are you sure?").await.unwrap();
    env.chunks(session.id, turn).await;
    env.settle(session.id).await;
    let later = format!("{:?}", env.model.requests().last().unwrap().chat_history);
    assert!(!later.contains("Base64("), "{later}");
    assert!(later.contains("You no longer see this picture"), "{later}");
    assert!(later.contains("/session/dot.gif"), "{later}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn tasks_exist_only_while_a_runner_is_connected(pool: PgPool) {
    use ai_background_task::entities::redis::runner::{RUNNER_KEY, RUNNER_SEEN, RunnerSeen};
    let probe =
        "({ tasks: typeof tasks, skills: (await skills.list()).map((skill) => skill.name) })";
    let env = env(
        pool,
        vec![
            script("c1", probe),
            answer("No runner."),
            answer("Checking for a runner"),
            script("c2", probe),
            answer("A runner."),
        ],
    )
    .await;
    env.redis
        .process(RUNNER_SEEN.remove(RUNNER_KEY))
        .await
        .unwrap();
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Is a runner there?").await.unwrap();
    let without = results(&env.chunks(session.id, turn).await)[0].clone();
    assert!(without.contains("\"tasks\":\"undefined\""), "{without}");
    assert!(!without.contains("encode-bluray"), "{without}");
    env.settle(session.id).await;

    env.redis
        .process(RUNNER_SEEN.put(RUNNER_KEY, RunnerSeen))
        .await
        .unwrap();
    let turn = env.send(session.id, "And now?").await.unwrap();
    let with = results(&env.chunks(session.id, turn).await)[0].clone();
    assert!(with.contains("\"tasks\":\"object\""), "{with}");
    assert!(with.contains("encode-bluray"), "{with}");
    env.redis
        .process(RUNNER_SEEN.remove(RUNNER_KEY))
        .await
        .unwrap();
}
