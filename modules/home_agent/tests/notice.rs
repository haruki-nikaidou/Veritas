//! The end of work told to the agent: in a turn of its own while the
//! sign-in that started the work is live, with the member's next message
//! otherwise, once however often it is told.

mod common;

use auth::events::session::RevocationReason;
use auth::services::session::EndMemberSessions;
use bytes::Bytes;
use common::env::{Env, answer, env, script};
use home_agent::entities::db::session::SessionId;
use home_agent::hooks::work::QueueWorkNotice;
use home_agent::services::session::{DeleteSession, GetSession, MessageView};
use kanau::processor::Processor;
use rig::test_utils::MockStreamEvent;
use service_storage::events::work::WorkEnded;
use service_storage::services::storage::{ListObjects, PutObject};
use service_storage::utils::key::ObjectKey;
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;
use wakuwaku::iggy::EventHandler;

const TEXT: &str =
    "Task 0190 (ffprobe) succeeded and stored 2 files. Read its outputs with tasks.get.";

fn ended(env: &Env, session: SessionId, turn: Uuid, work_id: Uuid) -> WorkEnded {
    WorkEnded {
        member_id: env.root.0,
        label: format!("home_agent:{}:{turn}", session.0),
        work_id,
        source: "ai_background_task".into(),
        succeeded: true,
        text: TEXT.into(),
        ended_at_unix_ms: 0,
    }
}

fn hook(env: &Env) -> QueueWorkNotice {
    QueueWorkNotice::new(env.notices.clone(), env.turns.clone(), env.files.clone())
}

/// The session's turns as `(state, sign_in)`, oldest first, once `count`
/// of them have ended; panics after ten seconds.
async fn ended_turns(env: &Env, session: SessionId, count: usize) -> Vec<(String, Option<Uuid>)> {
    for _ in 0..200 {
        let turns: Vec<(String, Option<Uuid>)> = sqlx::query_as(
            r#"SELECT "state", "sign_in" FROM "home_agent"."turn"
               WHERE "session_id" = $1 ORDER BY "started_at""#,
        )
        .bind(session.0)
        .fetch_all(&env.pool)
        .await
        .unwrap();
        if turns.len() >= count && turns.iter().all(|(state, _)| state != "running") {
            return turns;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the turns never ended");
}

async fn messages(env: &Env, session: SessionId) -> Vec<MessageView> {
    env.sessions
        .process(GetSession {
            guard: env.guard(env.root).await,
            id: session,
            before_seq: None,
        })
        .await
        .unwrap()
        .messages
}

/// A first exchange, titled: three model turns.
fn first_exchange() -> Vec<Vec<MockStreamEvent>> {
    vec![answer("Started."), answer("Probing a file")]
}

#[sqlx::test(migrations = "../../migrations")]
async fn work_that_ended_starts_a_turn_with_nobody_there(pool: PgPool) {
    let mut turns = first_exchange();
    turns.push(answer("Continued."));
    let env = env(pool, turns).await;
    let session = env.session(env.root).await;
    let first = env.send(session.id, "Probe the file").await.unwrap();
    env.chunks(session.id, first).await;
    env.settle(session.id).await;

    hook(&env)
        .handle(&[ended(&env, session.id, first.0, Uuid::now_v7())])
        .await
        .unwrap();

    let turns = ended_turns(&env, session.id, 2).await;
    assert_eq!(turns.len(), 2);
    assert!(
        turns
            .iter()
            .all(|(_, sign_in)| *sign_in == Some(env.sign_in))
    );
    assert_eq!(turns[1].0, "finished");
    assert_eq!(env.model.request_count(), 3);
    let messages = messages(&env, session.id).await;
    let told = messages
        .iter()
        .rev()
        .find_map(|message| match message {
            MessageView::User { text, internal, .. } => Some((text.clone(), *internal)),
            _ => None,
        })
        .unwrap();
    assert_eq!(told, (TEXT.to_owned(), true));
    let request = format!("{:?}", env.model.requests().last().unwrap());
    assert!(request.contains("Notice from Veritas"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_same_end_told_twice_starts_one_turn(pool: PgPool) {
    let mut turns = first_exchange();
    turns.push(answer("Continued."));
    let env = env(pool, turns).await;
    let session = env.session(env.root).await;
    let first = env.send(session.id, "Probe the file").await.unwrap();
    env.chunks(session.id, first).await;
    env.settle(session.id).await;

    let event = ended(&env, session.id, first.0, Uuid::now_v7());
    hook(&env)
        .handle(std::slice::from_ref(&event))
        .await
        .unwrap();
    ended_turns(&env, session.id, 2).await;
    hook(&env).handle(&[event]).await.unwrap();

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(ended_turns(&env, session.id, 2).await.len(), 2);
    assert_eq!(env.model.request_count(), 3);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_notice_waits_while_a_turn_runs_and_follows_it(pool: PgPool) {
    let mut turns = first_exchange();
    turns.push(script("c1", "fake.wait()"));
    turns.push(answer("Waited."));
    turns.push(answer("Continued."));
    let env = env(pool, turns).await;
    let session = env.session(env.root).await;
    let first = env.send(session.id, "Probe the file").await.unwrap();
    env.chunks(session.id, first).await;
    env.settle(session.id).await;

    let waiting = env.waiting.notified();
    env.send(session.id, "Wait a little").await.unwrap();
    waiting.await;
    // The second turn holds the session: the notice waits for it.
    hook(&env)
        .handle(&[ended(&env, session.id, first.0, Uuid::now_v7())])
        .await
        .unwrap();
    let held: i64 =
        sqlx::query_scalar(r#"SELECT count(*) FROM "home_agent"."turn" WHERE "session_id" = $1"#)
            .bind(session.id.0)
            .fetch_one(&env.pool)
            .await
            .unwrap();
    assert_eq!(held, 2);

    let turns = ended_turns(&env, session.id, 3).await;
    assert_eq!(turns.len(), 3);
    assert_eq!(env.model.request_count(), 5);
    let request = format!("{:?}", env.model.requests().last().unwrap());
    assert!(request.contains(TEXT));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_notice_waits_for_the_member_when_the_sign_in_ended(pool: PgPool) {
    let mut turns = first_exchange();
    turns.push(answer("Noted."));
    let env = env(pool, turns).await;
    let session = env.session(env.root).await;
    let first = env.send(session.id, "Probe the file").await.unwrap();
    env.chunks(session.id, first).await;
    env.settle(session.id).await;

    env.auth_sessions
        .process(EndMemberSessions {
            member: env.root,
            except: None,
            reason: RevocationReason::ByMember,
            actor: None,
        })
        .await
        .unwrap();
    hook(&env)
        .handle(&[ended(&env, session.id, first.0, Uuid::now_v7())])
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(ended_turns(&env, session.id, 1).await.len(), 1);
    let detail = env
        .sessions
        .process(GetSession {
            guard: env.guard(env.root).await,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert_eq!(detail.notices.len(), 1);
    assert_eq!(detail.notices[0].text, TEXT);

    let next = env.send(session.id, "What happened?").await.unwrap();
    env.chunks(session.id, next).await;
    env.settle(session.id).await;
    let messages = messages(&env, session.id).await;
    let notices = messages
        .iter()
        .rev()
        .find_map(|message| match message {
            MessageView::User { notices, .. } => Some(notices.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(notices, [TEXT]);
    let request = format!("{:?}", env.model.requests().last().unwrap());
    assert!(request.contains("Notices from Veritas"));
    let detail = env
        .sessions
        .process(GetSession {
            guard: env.guard(env.root).await,
            id: session.id,
            before_seq: None,
        })
        .await
        .unwrap();
    assert!(detail.notices.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn work_of_a_deleted_session_is_purged(pool: PgPool) {
    let env = env(pool, vec![]).await;
    let session = env.session(env.root).await;
    env.sessions
        .process(DeleteSession {
            guard: env.guard(env.root).await,
            id: session.id,
        })
        .await
        .unwrap();
    // A task stored its output after the session was deleted.
    env.session_files
        .process(PutObject {
            member: env.root,
            key: ObjectKey::parse(format!("{}/out/a.mkv", session.id.0)).unwrap(),
            body: Bytes::from_static(b"late"),
        })
        .await
        .unwrap();

    hook(&env)
        .handle(&[ended(&env, session.id, Uuid::now_v7(), Uuid::now_v7())])
        .await
        .unwrap();

    let left = env
        .session_files
        .process(ListObjects {
            member: env.root,
            prefix: format!("{}/", session.id.0),
            after: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert!(left.is_empty());
}
