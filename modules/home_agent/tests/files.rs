//! The agent's file system, through the VFDs of a run and the web app's
//! operations: what a session reaches, what deleting it leaves, what a
//! tool is handed, and the skill index.

mod common;

use agent_fs::{Child, FsError};
use bytes::Bytes;
use common::env::{Env, answer, env, results, script};
use home_agent::entities::db::session::SessionId;
use home_agent::error::Error;
use home_agent::services::files::{DeleteDirectory, DownloadFile, ListFiles, UploadFile};
use home_agent::services::session::DeleteSession;
use home_agent::utils::skill_file::SkillFile;
use kanau::processor::Processor;
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::services::grant::{Grant, GrantAccess, GrantService, RedeemGrant};
use service_storage::services::storage::{ListObjects, PutObject};
use service_storage::services::transfer::ObjectReader;
use service_storage::utils::key::ObjectKey;
use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
use sqlx::PgPool;
use time::macros::datetime;

/// Everything `file` still holds.
async fn read_whole(mut file: ObjectReader) -> Vec<u8> {
    let mut whole = Vec::new();
    while let Some(part) = file.next().await.unwrap() {
        whole.extend_from_slice(&part);
    }
    whole
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_session_reaches_its_own_files_only(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "await new DirectoryVFD('/session/notes').write('a.txt', 'kept'); \
                 const read = await new FileVFD('/session/notes/a.txt', { create: false }).readText(); \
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
        .process(DownloadFile {
            guard,
            session: Some(second.id),
            path: "/session/notes/a.txt".into(),
        })
        .await;
    assert!(matches!(read, Err(Error::Fs(FsError::NotFound))));

    let guard = env.guard(env.root).await;
    let read = env
        .files
        .process(DownloadFile {
            guard,
            session: Some(first.id),
            path: "/session/notes/a.txt".into(),
        })
        .await
        .unwrap();
    assert_eq!(read_whole(read).await, b"kept");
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
                "await new FileVFD('/skills/weekly-report/SKILL.md').write( \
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
async fn a_large_file_is_copied_granted_and_downloaded_but_not_read(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "const film = new FileVFD('/session/big/film.m2ts', { create: false }); \
                 let read; \
                 try { await film.read() } catch (e) { read = e.message } \
                 const copied = await film.copyTo(new DirectoryVFD('/home')); \
                 ({ read, copied: (await copied.stat()).size_bytes, path: copied.path, \
                    file: await film.grantRead(), \
                    dir: await new DirectoryVFD('/session/big').grantRead() })",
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
    let guard = env.guard(env.root).await;
    let download = env
        .files
        .process(DownloadFile {
            guard,
            session: None,
            path: "/home/film.m2ts".into(),
        })
        .await
        .unwrap();
    assert!(read_whole(download).await == vec![7_u8; size]);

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
async fn an_ass_file_becomes_webvtt_in_a_script(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                r#"
                const ass = new utils.AssSubtitle(new FileVFD("/session/uploads/ep01.ass"));
                const vtt = new utils.WebVttSubtitle();
                vtt.cues = ass.events
                  .filter(e => e.kind === "Dialogue" && !e.style.startsWith("Sign"))
                  .map(e => ({
                    start_ms: e.start_ms * 1.001,
                    end_ms: e.end_ms * 1.001,
                    settings: e.style === "Top" ? { line: "0%" } : {},
                    text: utils.AssSubtitle.parseText(e.text)
                      .map(t => t.kind === "text" ? t.text.replace(/&/g, "&amp;").replace(/</g, "&lt;")
                        : t.kind === "break" ? "\n" : "")
                      .join(""),
                  }));
                await new FileVFD("/session/ep01.vtt").write(vtt.toString());
                let refused;
                try { ass.events[2].name = "a,b"; ass.toString() } catch (e) { refused = e.message }
                ({ written: await new FileVFD("/session/ep01.vtt").readText(), refused,
                   warnings: ass.warnings, declared: describe("utils.AssSubtitle.events") })"#,
            ),
            answer("Done."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let file = "[Script Info]\r\n\
                [V4+ Styles]\r\n\
                Format: Name, Fontname\r\n\
                Style: Default,Arial\r\n\
                [Events]\r\n\
                Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n\
                Dialogue: 0,0:00:10.00,0:00:12.00,Default,,0,0,0,,{\\i1}A & B{\\i0}\\N<C>, D\r\n\
                Dialogue: 0,0:00:10.00,0:00:12.00,Sign 1,,0,0,0,,{\\p1}m 0 0{\\p0}\r\n\
                Dialogue: 0,0:00:20.00,0:00:21.00,Top,,0,0,0,,上\r\n";
    let utf16 = std::iter::once(0xfeff).chain(file.encode_utf16());
    env.session_files
        .process(PutObject {
            member: env.root,
            key: ObjectKey::parse(format!("{}/uploads/ep01.ass", session.id.0)).unwrap(),
            body: Bytes::from(utf16.flat_map(u16::to_le_bytes).collect::<Vec<u8>>()),
        })
        .await
        .unwrap();

    let turn = env.send(session.id, "Convert it").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let output: serde_json::Value = serde_json::from_str(&results(&chunks)[0]).unwrap();
    let output = &output["result"];
    assert_eq!(
        output["written"],
        "WEBVTT\n\n00:10.010 --> 00:12.012\nA &amp; B\n&lt;C>, D\n\n\
         00:20.020 --> 00:21.021 line:0%\n上\n",
        "{output}"
    );
    assert_eq!(output["refused"], "events[2].name has a comma");
    assert_eq!(output["warnings"], serde_json::json!([]));
    let declared = output["declared"].as_str().unwrap();
    assert!(declared.contains("events: AssEvent[];"), "{declared}");
    assert!(declared.contains("start_ms: integer;"), "{declared}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_uploaded_7z_is_unpacked_and_saved_in_a_script(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                r#"
                const files = utils.unpack(await new FileVFD("/session/uploads/subs.7z").read());
                for (const f of files) await new FileVFD("/session/subs/" + f.save_as).write(f.data);
                const saved = await Promise.all(
                  files.map(f => new FileVFD("/session/subs/" + f.save_as).readText()));
                ({ paths: files.map(f => f.path).sort(),
                   saved: saved.sort(),
                   listed: (await new DirectoryVFD("/session/subs/S_1").list()).length })"#,
            ),
            answer("Done."),
        ],
    )
    .await;
    let session = env.session(env.root).await;
    let mut writer = ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, data) in [("S 1/[A] 上.ass", "up"), ("S 1/[A] 下.ass", "down")] {
        writer
            .push_archive_entry(ArchiveEntry::new_file(name), Some(data.as_bytes()))
            .unwrap();
    }
    env.session_files
        .process(PutObject {
            member: env.root,
            key: ObjectKey::parse(format!("{}/uploads/subs.7z", session.id.0)).unwrap(),
            body: Bytes::from(writer.finish().unwrap().into_inner()),
        })
        .await
        .unwrap();

    let turn = env.send(session.id, "Unpack it").await.unwrap();
    let chunks = env.chunks(session.id, turn).await;
    let output: serde_json::Value = serde_json::from_str(&results(&chunks)[0]).unwrap();
    assert_eq!(
        output["result"],
        serde_json::json!({
            "paths": ["S 1/[A] 上.ass", "S 1/[A] 下.ass"],
            "saved": ["down", "up"],
            "listed": 2,
        }),
        "{output}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_tool_is_handed_a_vfd_as_a_grant_of_its_call(pool: PgPool) {
    let env = env(
        pool,
        vec![
            script(
                "c1",
                "const out = new DirectoryVFD('/session/out'); \
                 const note = await new DirectoryVFD('/home').write('note.txt', 'x'); \
                 const refused = []; \
                 for (const f of [() => fake.echo({ into: new DirectoryVFD('/skills/x') }), \
                                  () => fake.echo({ into: { '$vfd': {} } }), \
                                  () => new DirectoryVFD('/session').grantWrite(), \
                                  () => new FileVFD('/skills/x/SKILL.md').grantRead()]) { \
                   try { await f() } catch (e) { refused.push(e.message) } \
                 } \
                 ({ refused, canSend: [out.canSend, new DirectoryVFD('/skills').canSend], \
                    handed: await fake.echo({ into: out, file: note }), \
                    grant: await out.grantWrite() })",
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

/// What `path` of `session` holds directly, as the web app lists it.
async fn listed(env: &Env, session: SessionId, path: &str) -> Vec<Child> {
    let guard = env.guard(env.root).await;
    env.files
        .process(ListFiles {
            guard,
            session: Some(session),
            path: path.into(),
        })
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_directory_lists_what_it_holds_directly(pool: PgPool) {
    let env = env(pool, vec![]).await;
    let session = env.session(env.root).await;
    // More files in one directory, and more empty directories beside it,
    // than the storage answers at once.
    for n in 0..1001 {
        let key = format!("{}/disc/BDMV/{n:04}.clpi", session.id.0);
        env.session_files
            .process(PutObject {
                member: env.root,
                key: ObjectKey::parse(key).unwrap(),
                body: Bytes::from_static(b"1"),
            })
            .await
            .unwrap();
    }
    for n in 0..1000 {
        let key = format!("home_agent_session/{}/empty-{n:04}", session.id.0);
        env.directories
            .process(PutObject {
                member: env.root,
                key: ObjectKey::parse(key).unwrap(),
                body: Bytes::new(),
            })
            .await
            .unwrap();
    }
    let vfs = env.files.vfs(env.root, Some(session.id));
    for (path, body) in [
        ("/session/encode-01/film.mkv", "film"),
        ("/session/notes.txt", "note"),
    ] {
        vfs.write(path, Bytes::from(body)).await.unwrap();
    }
    vfs.make_dir("/session/out").await.unwrap();
    vfs.make_dir("/session/encode-01/logs").await.unwrap();
    let directory = |path: &str| Child::Directory(path.to_owned());

    // The session itself: nothing of what its directories hold.
    let top = listed(&env, session.id, "/session").await;
    assert_eq!(top.len(), 1004);
    assert_eq!(top[0], directory("/session/disc"));
    assert_eq!(top[1], directory("/session/empty-0000"));
    assert_eq!(top[1001], directory("/session/encode-01"));
    assert!(matches!(
        &top[1002],
        Child::File(file) if file.path == "/session/notes.txt" && file.size_bytes == 4
    ));
    assert_eq!(top[1003], directory("/session/out"));

    assert_eq!(
        listed(&env, session.id, "/session/disc").await,
        [directory("/session/disc/BDMV")]
    );
    let clips = listed(&env, session.id, "/session/disc/BDMV").await;
    assert_eq!(clips.len(), 1001);
    assert!(matches!(
        &clips[1000],
        Child::File(file) if file.path == "/session/disc/BDMV/1000.clpi"
    ));

    // A directory made beside a file, and one with nothing in it.
    let encode = listed(&env, session.id, "/session/encode-01").await;
    assert!(matches!(
        &encode[..],
        [Child::File(file), Child::Directory(made)]
            if file.path == "/session/encode-01/film.mkv" && made == "/session/encode-01/logs"
    ));
    assert_eq!(listed(&env, session.id, "/session/out").await, []);
}

/// Delete directory `path` of `session`, as the web app does.
async fn delete_directory(env: &Env, session: SessionId, path: &str) -> Result<bool, Error> {
    let guard = env.guard(env.root).await;
    env.files
        .process(DeleteDirectory {
            guard,
            session: Some(session),
            path: path.into(),
        })
        .await
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_directory_is_deleted_with_everything_under_it(pool: PgPool) {
    let env = env(pool, vec![]).await;
    let session = env.session(env.root).await;
    let vfs = env.files.vfs(env.root, Some(session.id));
    for path in [
        "/session/disc/BDMV/index.bdmv",
        "/session/disc/BDMV/STREAM/00001.m2ts",
        "/session/disc.txt",
        "/session/disc2/kept.txt",
    ] {
        vfs.write(path, Bytes::from_static(b"1")).await.unwrap();
    }
    for path in [
        "/session/disc/empty/deeper",
        "/session/disc2/empty",
        "/session/out",
    ] {
        vfs.make_dir(path).await.unwrap();
    }

    assert!(
        delete_directory(&env, session.id, "/session/disc")
            .await
            .unwrap()
    );
    // One made with nothing in it.
    assert!(
        delete_directory(&env, session.id, "/session/out/")
            .await
            .unwrap()
    );
    assert!(
        !delete_directory(&env, session.id, "/session/disc")
            .await
            .unwrap()
    );
    assert!(matches!(
        delete_directory(&env, session.id, "/session").await,
        Err(Error::Fs(FsError::InvalidPath(_)))
    ));

    // What only starts with its name stays: files, and directories made.
    let top = listed(&env, session.id, "/session").await;
    assert!(matches!(
        &top[..],
        [Child::File(file), Child::Directory(kept)]
            if file.path == "/session/disc.txt" && kept == "/session/disc2"
    ));
    let kept = listed(&env, session.id, "/session/disc2").await;
    assert!(matches!(
        &kept[..],
        [Child::Directory(made), Child::File(file)]
            if made == "/session/disc2/empty" && file.path == "/session/disc2/kept.txt"
    ));
}
