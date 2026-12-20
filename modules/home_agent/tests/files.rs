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
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::services::grant::{GrantAccess, GrantService, RedeemGrant};
use service_storage::services::storage::{ListObjects, PutObject};
use service_storage::utils::key::ObjectKey;
use sqlx::PgPool;
use time::macros::datetime;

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

#[sqlx::test(migrations = "../../migrations")]
async fn a_large_file_is_copied_and_granted_but_not_read(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "let read; \
                 try { files.read({ path: '/session/big/film.m2ts' }) } catch (e) { read = e.message } \
                 const copied = files.copy({ from: '/session/big/film.m2ts', to: '/home/film.m2ts' }); \
                 const file = files.grant({ path: '/session/big/film.m2ts', access: 'read' }); \
                 const dir = files.grant({ path: '/session/big', access: 'read' }); \
                 ({ read, copied: copied.size_bytes, file: file.grant, dir: dir.grant, \
                    expires: file.expires_in_seconds })",
            ),
            answer("Done."),
        ],
    )
    .await;
    common::pg(&env.pool)
        .process(UpsertMemberQuota {
            member: env.root,
            limit_bytes: 64 * 1024 * 1024,
            at: datetime!(2026-01-01 00:00),
        })
        .await
        .unwrap();
    let session = env.session(env.root).await;
    let size = 9 * 1024 * 1024;
    env.session_files
        .process(PutObject {
            member: env.root,
            key: ObjectKey::parse(format!("{}/big/film.m2ts", session.id.0)).unwrap(),
            body: Bytes::from(vec![7_u8; size]),
        })
        .await
        .unwrap();

    let turn = env.send(session.id, "Copy the film").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let output: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(&results(&chunks)[0]).unwrap()["result"].clone();
    assert_eq!(output["read"], "the file is larger than 8 MiB");
    assert_eq!(output["copied"], size);
    assert_eq!(output["expires"], 900);

    let grants = GrantService::new(env.redis.clone(), common::publisher().await);
    let file = grants
        .process(RedeemGrant {
            token: output["file"].as_str().unwrap().to_owned(),
            access: GrantAccess::Read,
        })
        .await
        .unwrap();
    assert!(!file.location.directory);
    assert_eq!(file.location.scope, "home_agent_session");
    assert_eq!(
        file.location.base,
        format!("{}/big/film.m2ts", session.id.0)
    );
    assert_eq!(
        file.label,
        format!("home_agent:{}:{}", session.id.0, turn.0)
    );
    let dir = grants
        .process(RedeemGrant {
            token: output["dir"].as_str().unwrap().to_owned(),
            access: GrantAccess::Read,
        })
        .await
        .unwrap();
    assert!(dir.location.directory);
    assert_eq!(dir.location.base, format!("{}/big/", session.id.0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_write_grant_names_a_directory(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "const refused = []; \
                 for (const path of ['/session', '/session/a.txt', '/skills/x']) { \
                   if (path === '/session/a.txt') files.write({ path, content: 'x' }); \
                   try { files.grant({ path, access: 'write' }) } catch (e) { refused.push(e.message) } \
                 } \
                 ({ refused, grant: files.grant({ path: '/session/out', access: 'write' }).grant })",
            ),
            answer("Done."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Grant").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let output: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(&results(&chunks)[0]).unwrap()["result"].clone();
    assert_eq!(
        output["refused"],
        serde_json::json!([
            "invalid path: name a directory to write into",
            "invalid path: that path is a file",
            "invalid path: only /session and /home can be granted",
        ])
    );
    let grants = GrantService::new(env.redis.clone(), common::publisher().await);
    let token = output["grant"].as_str().unwrap().to_owned();
    let redeemed = grants
        .process(RedeemGrant {
            token: token.clone(),
            access: GrantAccess::Write,
        })
        .await
        .unwrap();
    assert!(redeemed.location.directory);
    assert_eq!(redeemed.location.base, format!("{}/out/", session.id.0));
    let read = grants
        .process(RedeemGrant {
            token,
            access: GrantAccess::Read,
        })
        .await;
    assert!(matches!(
        read,
        Err(service_storage::error::Error::GrantInvalid)
    ));
}
