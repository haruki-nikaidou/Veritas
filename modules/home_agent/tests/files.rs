//! The agent's file system, through the VFDs of a run and the web app's
//! operations: what a session reaches, what deleting it leaves, what a
//! tool is handed, and the skill index.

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
use service_storage::services::grant::{Grant, GrantAccess, GrantService, RedeemGrant};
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
                "new DirectoryVFD('/session/notes').write('a.txt', 'kept'); \
                 const read = new FileVFD('/session/notes/a.txt', { create: false }).readText(); \
                 let outside; \
                 try { new FileVFD('/etc/passwd') } catch (e) { outside = e.message } \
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
    let env = env(
        pool,
        vec![
            script("c1", "new DirectoryVFD('/session/out'); 1"),
            answer("Done."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Make a directory").await.unwrap();
    env.chunks(session.id, turn).await;
    env.settle(session.id).await;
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
    let made = || async {
        env.directories
            .process(ListObjects {
                member: env.root,
                prefix: format!("home_agent_session/{}/", session.id.0),
                after: None,
                limit: 10,
            })
            .await
            .unwrap()
    };
    assert_eq!(made().await.len(), 1);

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
    assert!(made().await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_skill_index_follows_writes(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "new FileVFD('/skills/weekly-report/SKILL.md').write( \
                 '---\\nname: weekly-report\\ndescription: Rewritten by a script.\\n---\\nBody')",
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
                "const film = new FileVFD('/session/big/film.m2ts', { create: false }); \
                 let read; \
                 try { film.read() } catch (e) { read = e.message } \
                 const copied = film.copyTo(new DirectoryVFD('/home')); \
                 ({ read, copied: copied.stat().size_bytes, path: copied.path, \
                    file: film.grantRead(), dir: new DirectoryVFD('/session/big').grantRead() })",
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
    assert_eq!(output["path"], "/home/film.m2ts");

    let grants = GrantService::new(env.redis.clone(), common::publisher().await);
    let file = grants
        .process(RedeemGrant {
            grant: Grant::Token(output["file"].as_str().unwrap().to_owned()),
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
            grant: Grant::Token(output["dir"].as_str().unwrap().to_owned()),
            access: GrantAccess::Read,
        })
        .await
        .unwrap();
    assert!(dir.location.directory);
    assert_eq!(dir.location.base, format!("{}/big/", session.id.0));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_tool_is_handed_a_vfd_as_a_grant_of_its_call(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "const out = new DirectoryVFD('/session/out'); \
                 const note = new DirectoryVFD('/home').write('note.txt', 'x'); \
                 const refused = []; \
                 for (const f of [() => fake.echo({ into: new DirectoryVFD('/skills/x') }), \
                                  () => fake.echo({ into: { '$vfd': {} } }), \
                                  () => new DirectoryVFD('/session').grantWrite(), \
                                  () => new FileVFD('/skills/x/SKILL.md').grantRead()]) { \
                   try { f() } catch (e) { refused.push(e.message) } \
                 } \
                 ({ refused, canSend: [out.canSend, new DirectoryVFD('/skills').canSend], \
                    handed: fake.echo({ into: out, file: note }), grant: out.grantWrite() })",
            ),
            answer("Done."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let turn = env.send(session.id, "Hand a directory").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let output: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(&results(&chunks)[0]).unwrap()["result"].clone();
    assert_eq!(
        output["refused"],
        serde_json::json!([
            "invalid path: files under /skills cannot be sent",
            "`$vfd` is reserved for VFDs",
            "invalid path: name a directory to write into",
            "invalid path: only /session and /home can be granted",
        ])
    );
    assert_eq!(output["canSend"], serde_json::json!([true, false]));

    let label = format!("home_agent:{}:{}", session.id.0, turn.0);
    let grants = GrantService::new(env.redis.clone(), common::publisher().await);
    let handed =
        |field: &str| -> Grant { serde_json::from_value(output["handed"][field].clone()).unwrap() };
    let into = grants
        .process(RedeemGrant {
            grant: handed("into"),
            access: GrantAccess::Write,
        })
        .await
        .unwrap();
    assert!(into.location.directory);
    assert_eq!(into.location.member, env.root);
    assert_eq!(into.location.scope, "home_agent_session");
    assert_eq!(into.location.base, format!("{}/out/", session.id.0));
    assert_eq!(into.label, label);
    let file = grants
        .process(RedeemGrant {
            grant: handed("file"),
            access: GrantAccess::Read,
        })
        .await
        .unwrap();
    assert!(!file.location.directory);
    assert_eq!(file.location.scope, "home_agent_home");
    assert_eq!(file.location.base, "note.txt");

    let token = output["grant"].as_str().unwrap().to_owned();
    let redeemed = grants
        .process(RedeemGrant {
            grant: Grant::Token(token.clone()),
            access: GrantAccess::Write,
        })
        .await
        .unwrap();
    assert_eq!(redeemed.location.base, format!("{}/out/", session.id.0));
    assert_eq!(redeemed.label, label);
    let read = grants
        .process(RedeemGrant {
            grant: Grant::Token(token),
            access: GrantAccess::Read,
        })
        .await;
    assert!(matches!(
        read,
        Err(service_storage::error::Error::GrantInvalid)
    ));
}
