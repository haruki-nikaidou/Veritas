//! The agent's file system, through the `files` object of a run and the
//! web app's operations: what a session reaches, what deleting it leaves,
//! and the skill index.

mod common;

use agent_fs::FsError;
use bytes::Bytes;
use common::env::{answer, env, results, script};
use home_agent::error::Error;
use home_agent::services::files::{ReadFile, UploadFile};
use home_agent::services::session::DeleteSession;
use home_agent::utils::skill_file::SkillFile;
use kanau::processor::Processor;
use service_storage::services::storage::ListObjects;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn a_session_reaches_its_own_files_only(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "files.write({ path: '/session/notes/a.txt', content: 'kept' }); \
                 const read = files.read({ path: '/session/notes/a.txt' }).content; \
                 let outside; \
                 try { files.read({ path: '/etc/passwd' }) } catch (e) { outside = e.message } \
                 ({ read, outside })",
            ),
            answer("Done."),
        ],
    )
    .await;
    let first = env.session(env.root).await;
    let turn = env.send(first.id, "Keep a note").await.unwrap();
    let chunks = env.chunks(first.id, turn).await;
    let output = &results(&chunks)[0];
    assert!(output.contains("\"read\":\"kept\""), "{output}");
    assert!(
        output.contains("the path is outside what this session may reach"),
        "{output}"
    );
    env.settle(first.id).await;

    let second = env.session(env.root).await;
    let guard = env.guard(env.root).await;
    let read = env
        .files
        .process(ReadFile {
            guard,
            session: Some(second.id),
            path: "/session/notes/a.txt".into(),
        })
        .await;
    assert!(matches!(read, Err(Error::Fs(FsError::NotFound))));

    let guard = env.guard(env.root).await;
    let read = env
        .files
        .process(ReadFile {
            guard,
            session: Some(first.id),
            path: "/session/notes/a.txt".into(),
        })
        .await
        .unwrap();
    assert_eq!(read, Bytes::from_static(b"kept"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn deleting_a_session_deletes_its_files(pool: PgPool) {
    let env = env(pool, vec![]).await;
    let session = env.session(env.root).await;
    let guard = env.guard(env.root).await;
    let uploaded = env
        .files
        .process(UploadFile {
            guard,
            session: session.id,
            filename: "../My résumé.pdf".into(),
            body: Bytes::from_static(b"%PDF"),
        })
        .await
        .unwrap();
    assert_eq!(uploaded.path, "/session/uploads/_My_r_sum_.pdf");

    let guard = env.guard(env.root).await;
    env.sessions
        .process(DeleteSession {
            guard,
            id: session.id,
        })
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

#[sqlx::test(migrations = "../../migrations")]
async fn the_skill_index_follows_writes(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "files.write({ path: '/skills/weekly-report/SKILL.md', content: \
                 '---\\nname: weekly-report\\ndescription: Rewritten by a script.\\n---\\nBody' })",
            ),
            answer("Done."),
        ],
    )
    .await;
    env.skills
        .save(
            env.root,
            SkillFile {
                name: "weekly-report".into(),
                description: "Use for the weekly report.".into(),
                enabled: true,
                body: "1. List the week.".into(),
            },
        )
        .await
        .unwrap();
    let index = env.skills.index(env.root).await.unwrap();
    assert_eq!(index.len(), 1);
    assert_eq!(index[0].description, "Use for the weekly report.");

    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Rewrite the skill").await.unwrap();
    env.chunks(session.id, turn).await;
    let index = env.skills.index(env.root).await.unwrap();
    assert_eq!(index[0].description, "Rewritten by a script.");
}
