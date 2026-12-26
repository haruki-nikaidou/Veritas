use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use bytes::Bytes;
use serde_json::json;

use super::*;
use crate::files::{Child, FileFuture, Node};
use crate::host::{HostError, HostFuture, HostObject, MethodSpec, api_index};

#[derive(schemars::JsonSchema)]
#[allow(dead_code)]
struct Say {
    x: String,
}

struct Echo;

impl HostObject for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }
    fn description(&self) -> &'static str {
        "Echoes"
    }
    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            MethodSpec {
                name: "say",
                description: "Says x",
                input: Some(ai_toolset::TypeSpec::input::<Say>()),
                output: None,
            },
            MethodSpec {
                name: "fail",
                description: "Fails",
                input: None,
                output: None,
            },
        ]
    }
    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "say" => Ok(json!({ "said": args.into_iter().next().unwrap_or(Value::Null) })),
                _ => Err(HostError::new("nope")),
            }
        })
    }
}

/// Files in memory under two mounts: `/m`, whose files can be sent,
/// and `/ro`, whose cannot.
#[derive(Default)]
pub(crate) struct Disk {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    dirs: Mutex<BTreeSet<String>>,
}

impl Disk {
    pub(crate) fn files(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
        self.files.lock().unwrap()
    }

    fn is_dir(&self, path: &str) -> bool {
        path == "/m"
            || path == "/ro"
            || self.dirs.lock().unwrap().contains(path)
            || self
                .files()
                .keys()
                .any(|file| file.starts_with(&format!("{path}/")))
    }
}

impl FileSystem for Disk {
    fn canonical(&self, path: &str, directory: bool) -> Result<String, HostError> {
        let path = path.strip_suffix('/').unwrap_or(path);
        if !(path == "/m" || path.starts_with("/m/") || path == "/ro" || path.starts_with("/ro/"))
            || path.contains("..")
        {
            return Err(HostError::new("outside"));
        }
        if !directory && (path == "/m" || path == "/ro") {
            return Err(HostError::new("a file path is needed"));
        }
        Ok(path.to_owned())
    }

    fn can_send(&self, path: &str) -> bool {
        path.starts_with("/m")
    }

    fn send(&self, path: &str, directory: bool) -> Result<Value, HostError> {
        if !self.can_send(path) {
            return Err(HostError::new("cannot be sent"));
        }
        Ok(json!({ "path": path, "directory": directory }))
    }

    fn stat<'a>(&'a self, path: &'a str) -> FileFuture<'a, Option<Node>> {
        Box::pin(async move {
            if let Some(body) = self.files().get(path) {
                return Ok(Some(Node::File {
                    size_bytes: body.len() as u64,
                    modified: "2026-01-01T00:00:00Z".to_owned(),
                }));
            }
            Ok(self.is_dir(path).then_some(Node::Directory))
        })
    }

    fn make_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, ()> {
        Box::pin(async move {
            if self.files().contains_key(path) {
                return Err(HostError::new("that path is a file"));
            }
            self.dirs.lock().unwrap().insert(path.to_owned());
            Ok(())
        })
    }

    fn list<'a>(&'a self, path: &'a str) -> FileFuture<'a, Vec<Child>> {
        Box::pin(async move {
            let prefix = format!("{path}/");
            let mut children = BTreeMap::new();
            let dirs = self.dirs.lock().unwrap().clone();
            for (entry, directory) in self
                .files()
                .keys()
                .map(|file| (file.clone(), false))
                .chain(dirs.into_iter().map(|dir| (dir, true)))
            {
                if let Some(rest) = entry.strip_prefix(&prefix) {
                    match rest.split_once('/') {
                        Some((name, _)) => children.insert(format!("{prefix}{name}"), true),
                        None => children.insert(entry.clone(), directory),
                    };
                }
            }
            Ok(children
                .into_iter()
                .map(|(path, directory)| Child { path, directory })
                .collect())
        })
    }

    fn read<'a>(&'a self, path: &'a str, max_bytes: u64) -> FileFuture<'a, Bytes> {
        Box::pin(async move {
            let body = self
                .files()
                .get(path)
                .cloned()
                .ok_or_else(|| HostError::new("no such file"))?;
            if body.len() as u64 > max_bytes {
                return Err(HostError::new("past the memory"));
            }
            Ok(Bytes::from(body))
        })
    }

    fn write<'a>(&'a self, path: &'a str, body: Bytes) -> FileFuture<'a, ()> {
        Box::pin(async move {
            self.files().insert(path.to_owned(), body.to_vec());
            Ok(())
        })
    }

    fn copy<'a>(&'a self, from: &'a str, to: &'a str) -> FileFuture<'a, ()> {
        Box::pin(async move {
            let body = self
                .files()
                .get(from)
                .cloned()
                .ok_or_else(|| HostError::new("no such file"))?;
            self.files().insert(to.to_owned(), body);
            Ok(())
        })
    }

    fn remove<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool> {
        Box::pin(async move { Ok(self.files().remove(path).is_some()) })
    }

    fn remove_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool> {
        Box::pin(async move {
            let under = format!("{path}/");
            let mut files = self.files();
            let mut dirs = self.dirs.lock().unwrap();
            let had = (files.len(), dirs.len());
            files.retain(|file, _| !file.starts_with(&under));
            dirs.retain(|dir| dir != path && !dir.starts_with(&under));
            Ok((files.len(), dirs.len()) != had)
        })
    }

    fn grant<'a>(&'a self, _: &'a str, _: bool, write: bool) -> FileFuture<'a, String> {
        Box::pin(async move { Ok(if write { "grt_w" } else { "grt_r" }.to_owned()) })
    }
}

fn session() -> ScriptSession {
    session_with(Limits::default())
}

fn globals() -> Globals {
    Globals {
        hosts: vec![Arc::new(Echo)],
        files: Some(Arc::new(Disk::default())),
        ..Globals::default()
    }
}

fn session_with(limits: Limits) -> ScriptSession {
    let Ok(session) = ScriptSession::spawn(globals(), limits, tokio::runtime::Handle::current())
    else {
        unreachable!("spawning the thread failed")
    };
    session
}

pub(crate) async fn run(session: &ScriptSession, code: &str) -> EvalOutput {
    match session.eval(code.into()).await {
        Ok(output) => output,
        Err(error) => unreachable!("{code}: {error}"),
    }
}

pub(crate) async fn value(session: &ScriptSession, code: &str) -> Value {
    match run(session, code).await.result {
        Ok(value) => value,
        Err(error) => unreachable!("{code}: {error}"),
    }
}

fn output(name: &str, value: Value) -> Output {
    Output {
        name: name.to_owned(),
        value,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn globals_persist_between_evals() {
    let session = session();
    value(&session, "var n = 1").await;
    assert_eq!(value(&session, "n + 1").await, json!(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_later_input_may_declare_a_name_again() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "const x = 1; let n = 0; const inc = () => ++n; class C {}; x"
        )
        .await,
        json!(1)
    );
    // `inc` shares `n` with the later input that assigns it.
    assert_eq!(
        value(&session, "const x = 2; class C {}; n = 10; inc(); x + n").await,
        json!(13)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_input_keeps_what_the_session_declared() {
    let session = session();
    value(&session, "const k = 1").await;
    let unparsed = run(&session, "syntax error (").await;
    assert!(
        matches!(unparsed.result, Err(ScriptError::Thrown(_))),
        "{unparsed:?}"
    );
    let thrown = run(&session, "let a = 2; throw new Error('boom')").await;
    assert!(
        matches!(thrown.result, Err(ScriptError::Thrown(_))),
        "{thrown:?}"
    );
    assert_eq!(value(&session, "k + a").await, json!(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn prints_are_kept_in_order_even_when_the_input_throws() {
    let session = session();
    let output = run(
        &session,
        "print('g', await echo.say(1)); print('g', 2); console.log('before');\n\
         throw new Error('boom')",
    )
    .await;
    assert_eq!(
        output.outputs,
        vec![
            self::output("g", json!({ "said": 1 })),
            self::output("g", json!(2)),
        ]
    );
    assert_eq!(output.logs, vec!["before".to_owned()]);
    let Err(ScriptError::Thrown(message)) = output.result else {
        unreachable!("the input throws: {output:?}")
    };
    // Only positions in the input are shown.
    assert_eq!(message.lines().next(), Some("Error: boom"), "{message}");
    assert!(!message.contains("__repl"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_print_at_the_end_counts_its_value_once() {
    let session = session_with(Limits {
        max_result_bytes: 64,
        ..Limits::default()
    });
    // Over half the limit, so twice would not fit.
    let output = run(&session, "print('a', 'x'.repeat(40))").await;
    assert_eq!(
        output.outputs,
        vec![self::output("a", json!("x".repeat(40)))]
    );
    assert_eq!(output.result, Ok(Value::Null));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_print_over_the_limit_throws_and_keeps_nothing() {
    let session = session_with(Limits {
        max_result_bytes: 64,
        ..Limits::default()
    });
    let output = run(
        &session,
        "print('a', 'x'.repeat(4)); \
         try { print('b', 'x'.repeat(100)) } catch (e) { e.message }",
    )
    .await;
    assert_eq!(output.outputs, vec![self::output("a", json!("xxxx"))]);
    assert_eq!(output.result, Ok(json!("the output limit is reached")));
}

#[tokio::test(flavor = "multi_thread")]
async fn host_call_round_trips_json() {
    let session = session();
    assert_eq!(
        value(&session, "await echo.say({a:[1,2]})").await,
        json!({"said": {"a": [1, 2]}})
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn host_error_is_catchable() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "try { await echo.fail() } catch (e) { e.message }"
        )
        .await,
        json!("nope")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn endless_loop_hits_the_limit() {
    let session = session();
    let result = run(&session, "while(true){}").await.result;
    assert!(
        matches!(result, Err(ScriptError::Limit("loop iterations"))),
        "{result:?}"
    );
    assert_eq!(value(&session, "1").await, json!(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn has_no_ambient_capabilities() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "[typeof require, typeof fetch, typeof process, typeof Deno].join()"
        )
        .await,
        json!("undefined,undefined,undefined,undefined")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn console_lines_are_captured() {
    let session = session();
    let output = run(&session, "console.log('a', 1); console.error('b'); 3").await;
    assert_eq!(output.logs, vec!["a 1".to_owned(), "b".to_owned()]);
    assert_eq!(output.result, Ok(json!(3)));
}

#[tokio::test(flavor = "multi_thread")]
async fn describe_declares_an_object_or_one_method() {
    let session = session();
    let say = "  /** Says x */\n  say(input: Say): Promise<unknown>;\n";
    assert_eq!(
        value(&session, "describe('echo.say', 0)").await,
        json!(format!(
            "declare const echo: {{\n{say}}};\n\n// Not declared: Say. \
             describe(\"echo.say\", 1) declares them.\n"
        ))
    );
    let whole = format!(
        "/** Echoes */\ndeclare const echo: {{\n{say}  /** Fails */\n  fail(): Promise<unknown>;\n}};\n\
         \ninterface Say {{\n  x: string;\n}}\n"
    );
    // One level of types is the default.
    for code in [
        "describe('echo')",
        "describe('echo', 1)",
        "describe('echo', Infinity)",
    ] {
        assert_eq!(value(&session, code).await, json!(whole), "{code}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn describe_throws_for_a_name_nothing_has() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "['echo.nope', 'nope', 'FileVFD.nope', undefined].map(name => { \
                 try { describe(name) } catch (e) { return e.message } \
             }).concat([-1, NaN, 'all'].map(depth => { \
                 try { describe('echo', depth) } catch (e) { return e.message } \
             }))"
        )
        .await,
        json!([
            "nothing is named `echo.nope`",
            "nothing is named `nope`",
            "nothing is named `FileVFD.nope`",
            "describe takes the name of an object or of one of its methods",
            "describe's depth is a number from 0",
            "describe's depth is a number from 0",
            "describe's depth is a number from 0",
        ])
    );
}

#[test]
fn the_index_declares_each_objects_calls_without_their_types() {
    let globals = globals();
    let index = api_index(&globals);
    assert!(
        index.starts_with(
            "/** Echoes */\ndeclare const echo: {\n  say(input: Say): Promise<unknown>;\n  \
             fail(): Promise<unknown>;\n};\n"
        ),
        "{index}"
    );
    assert!(
        index.contains("\ndeclare class FileVFD extends VirtualFileDescriptor {\n"),
        "{index}"
    );
    assert!(!index.contains("interface"), "{index}");
    let hosts_only = Globals {
        files: None,
        ..globals
    };
    assert!(!api_index(&hosts_only).contains("class"));
}

#[tokio::test(flavor = "multi_thread")]
async fn describe_declares_a_class_or_one_member() {
    let session = session();
    assert_eq!(
        value(&session, "describe('DirectoryVFD.file')").await,
        json!(
            "declare class DirectoryVFD extends VirtualFileDescriptor {\n  \
             /** The file `name` in it; nothing is looked up. */\n  \
             file(name: string): FileVFD;\n}\n"
        )
    );
    // Every method the class has is declared, and no other.
    assert_eq!(
        value(
            &session,
            "[FileVFD, DirectoryVFD].map(type => { \
                 const declared = describe(type.name).split('\\n') \
                     .map(line => /^  (\\w+)\\(/.exec(line)).filter(Boolean).map(m => m[1]); \
                 return Object.getOwnPropertyNames(type.prototype).sort().join() \
                     === declared.sort().join() \
             })"
        )
        .await,
        json!([true, true])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn vfds_reach_the_file_system() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "const out = new DirectoryVFD('/m/out/'); \
             const note = await out.write('a.txt', 'hi'); \
             await (await out.dir('sub')).write('b.bin', new Uint8Array([1, 2, 255])); \
             const copy = await note.copyTo(new DirectoryVFD('/m/kept')); \
             [note instanceof FileVFD, note instanceof VirtualFileDescriptor, \
              out instanceof DirectoryVFD, note.path, note.canSend, \
              new FileVFD('/ro/x').canSend, await note.readText(), \
              Array.from(out.file('sub').path === '/m/out/sub' && await new FileVFD('/m/out/sub/b.bin', { create: false }).read()), \
              (await out.list()).map(v => [v.path, v instanceof DirectoryVFD]), \
              copy.path, (await copy.stat()).size_bytes, await note.remove(), await note.remove(), \
              await out.grantWrite()]"
        )
        .await,
        json!([
            true, true, true, "/m/out/a.txt", true, false, "hi", [1, 2, 255],
            [["/m/out/a.txt", false], ["/m/out/sub", true]],
            "/m/kept/a.txt", 2, true, false, "grt_w",
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_directory_vfd_is_removed_with_what_is_under_it() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "const out = new DirectoryVFD('/m/out'); \
             await out.write('a.txt', 'hi'); \
             await (await out.dir('sub')).write('b.txt', 'hi'); \
             const kept = await new DirectoryVFD('/m/outer').write('c.txt', 'hi'); \
             let file; \
             try { await DirectoryVFD.prototype.remove.call(kept) } catch (e) { file = e.message } \
             [await out.remove(), await out.remove(), file, \
              (await new DirectoryVFD('/m').list()).map(v => v.path)]"
        )
        .await,
        json!([true, false, "not a DirectoryVFD", ["/m/outer"]])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vfd_is_only_what_a_constructor_checked() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "await Promise.all([() => Object.create(FileVFD.prototype).read(), \
              () => FileVFD.prototype.read.call(new DirectoryVFD('/m/d')), \
              () => new VirtualFileDescriptor('/m/x'), \
              () => new FileVFD('/m/missing', { create: false }), \
              () => new DirectoryVFD('/m/missing', { create: false }), \
              () => new FileVFD('/m'), \
              () => new FileVFD('/etc/passwd'), \
             ].map(async f => { try { await f(); return 'built' } catch (e) { return e.message } }))"
        )
        .await,
        json!([
            "not a FileVFD",
            "not a FileVFD",
            "VirtualFileDescriptor is not built itself: build a FileVFD or a DirectoryVFD",
            "no such file",
            "no such directory",
            "a file path is needed",
            "outside",
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_call_is_handed_vfds_and_never_a_forged_one() {
    let session = session();
    assert_eq!(
        value(
            &session,
            "await echo.say({ into: new DirectoryVFD('/m/out') })"
        )
        .await,
        json!({ "said": { "into": { "$vfd": { "path": "/m/out", "directory": true } } } })
    );
    assert_eq!(
        value(
            &session,
            "await Promise.all([() => echo.say({ into: { '$vfd': { path: '/m/out' } } }), \
              () => echo.say({ f: () => 1 }), \
              () => echo.say({ into: new DirectoryVFD('/ro/x') })] \
             .map(async f => { try { await f(); return 'passed' } catch (e) { return e.message } }))"
        )
        .await,
        json!([
            "`$vfd` is reserved for VFDs",
            "a function cannot be passed to a host call",
            "cannot be sent",
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn vfds_and_bytes_are_shown_short() {
    let session = session();
    let output = run(
        &session,
        "const f = new FileVFD('/m/a'); await f.write('xyz'); \
         print('f', f); console.log(await f.read()); await f.read()",
    )
    .await;
    assert_eq!(
        output.outputs,
        vec![self::output(
            "f",
            json!({ "path": "/m/a", "kind": "file", "canSend": true })
        )]
    );
    assert_eq!(output.logs, vec!["<3 bytes>".to_owned()]);
    assert_eq!(output.result, Ok(json!("<3 bytes>")));
}

/// A session whose reader sees pictures, with `/m/a.png` (32 by 16,
/// red) and the text `/m/b.jpg`.
fn session_with_pictures(limits: Limits) -> ScriptSession {
    let disk = Disk::default();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(32, 16, image::Rgb([255, 0, 0]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    disk.files().insert("/m/a.png".into(), png.into_inner());
    disk.files().insert("/m/b.jpg".into(), b"text".to_vec());
    let globals = Globals {
        files: Some(Arc::new(disk)),
        pictures: true,
        ..Globals::default()
    };
    ScriptSession::spawn(globals, limits, tokio::runtime::Handle::current()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn shown_pictures_are_in_the_result_in_order() {
    let session = session_with_pictures(Limits::default());
    let output = run(
        &session,
        "const f = new FileVFD('/m/a.png'); \
         await show('plain', f); await show('carded', f, { title_card: true })",
    )
    .await;
    assert_eq!(output.result, Ok(Value::Null));
    let [plain, carded] = output.pictures.as_slice() else {
        unreachable!("two are shown: {output:?}")
    };
    assert_eq!(
        (plain.name.as_str(), plain.path.as_str()),
        ("plain", "/m/a.png")
    );
    assert_eq!(carded.name, "carded");
    let corner = |picture: &Picture| {
        let image = image::load_from_memory(&picture.body).unwrap().into_rgb8();
        assert_eq!(image.dimensions(), (32, 16));
        image.get_pixel(1, 1).0[0]
    };
    assert_eq!(corner(plain), 255);
    assert!(corner(carded) < 64);
    // The next input starts without them.
    assert_eq!(run(&session, "1").await.pictures, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_shown_throws_and_is_left_out() {
    let session = session_with_pictures(Limits {
        max_pictures: 2,
        ..Limits::default()
    });
    let output = run(
        &session,
        "const f = new FileVFD('/m/a.png'); \
         const tried = []; \
         for (const g of [() => show('text', new FileVFD('/m/b.jpg')), \
              () => show('missing', new FileVFD('/m/c.png')), \
              () => show('directory', new DirectoryVFD('/m/d')), \
              () => show('path', '/m/a.png'), \
              () => show(f), \
              () => show('x'.repeat(65 * 1024), f), \
              () => show('one', f)]) \
             { try { await g(); tried.push('shown') } catch (e) { tried.push(e.message) } } \
         tried",
    )
    .await;
    assert_eq!(
        output.result,
        Ok(json!([
            "the file is no picture that can be shown: JPEG, PNG, GIF or WebP",
            "no such file",
            "show takes a name and a FileVFD",
            "show takes a name and a FileVFD",
            "show takes a name and a FileVFD",
            "the output limit is reached",
            "shown",
        ]))
    );
    let names: Vec<&str> = output.pictures.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["one"]);
    // The limit is the session's, not the input's.
    assert_eq!(
        value(
            &session,
            "await show('two', f); try { await show('three', f) } catch (e) { e.message }"
        )
        .await,
        json!("no more pictures can be shown in this reply")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_reader_of_pictures_is_offered_show() {
    let blind = session();
    assert_eq!(
        value(
            &blind,
            "[typeof show, (() => { try { describe('show') } catch (e) { return e.message } })()]"
        )
        .await,
        json!(["undefined", "nothing is named `show`"])
    );
    assert!(!api_index(&globals()).contains("function show("));

    let globals = Globals {
        pictures: true,
        ..globals()
    };
    let index = api_index(&globals);
    let described = value(
        &session_with_pictures(Limits::default()),
        "describe('show')",
    )
    .await;
    let declaration = "\ndeclare function show(name: string, file: FileVFD, \
                       options?: { title_card?: boolean }): Promise<void>;\n";
    assert!(described.as_str().unwrap().ends_with(declaration));
    assert!(index.ends_with(described.as_str().unwrap()), "{index}");
}

#[tokio::test(flavor = "multi_thread")]
async fn memory_is_refused_past_the_limit() {
    let session = session_with(Limits {
        max_memory_bytes: 64 * 1024 * 1024,
        ..Limits::default()
    });
    // A buffer is refused before it is allocated, and the error is
    // catchable.
    assert_eq!(
        value(
            &session,
            "try { new Uint8Array(100 * 1024 * 1024); 'allocated' } catch (e) { e.name }"
        )
        .await,
        json!("RangeError")
    );
    // A read that would not fit is refused before it is made.
    assert_eq!(
        value(
            &session,
            "const big = new FileVFD('/m/big'); \
             await big.write(new Uint8Array(40 * 1024 * 1024)); \
             const held = await big.read(); \
             try { await big.read(); 'read' } catch (e) { e.message }"
        )
        .await,
        json!("past the memory")
    );
    // A native call past the limit stops the input, uncatchably. Whether
    // the session still holds too much once the input unwound depends
    // on what the engine keeps of the stopped frame.
    let stopped = run(
        &session,
        "try { const keep = []; \
               for (let i = 0; i < 96; i++) keep.push('x'.repeat(1024).repeat(1024) + i); \
               print('n', 1) } \
         catch (e) { 'caught' }",
    )
    .await;
    assert!(
        matches!(
            stopped.result,
            Err(ScriptError::Limit("memory") | ScriptError::OutOfMemory)
        ),
        "{stopped:?}"
    );
    assert_eq!(value(&session, "1 + 1").await, json!(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_input_over_the_limit_resets_the_session() {
    let session = session_with(Limits {
        max_memory_bytes: 64 * 1024 * 1024,
        ..Limits::default()
    });
    value(&session, "var kept = 1").await;
    let over = run(
        &session,
        "var keep = []; for (let i = 0; i < 96; i++) keep.push('x'.repeat(1024).repeat(1024) + i); 1",
    )
    .await;
    assert_eq!(over.result, Err(ScriptError::OutOfMemory));
    assert_eq!(value(&session, "typeof kept").await, json!("undefined"));
}

/// A room: `meet` answers once as many calls are in it as it holds, and
/// `nap` after a while.
struct Room {
    barrier: tokio::sync::Barrier,
}

impl HostObject for Room {
    fn name(&self) -> &'static str {
        "room"
    }
    fn description(&self) -> &'static str {
        "A room"
    }
    fn methods(&self) -> Vec<MethodSpec> {
        ["meet", "nap"]
            .into_iter()
            .map(|name| MethodSpec {
                name,
                description: "",
                input: None,
                output: None,
            })
            .collect()
    }
    fn call<'a>(&'a self, method: &'a str, _: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "meet" => {
                    self.barrier.wait().await;
                }
                _ => tokio::time::sleep(Duration::from_millis(20)).await,
            }
            Ok(Value::Null)
        })
    }
}

/// A session with a room that holds `size`, beside `echo` and the files.
fn session_with_room(size: usize, limits: Limits) -> ScriptSession {
    let mut globals = globals();
    globals.hosts.push(Arc::new(Room {
        barrier: tokio::sync::Barrier::new(size),
    }));
    ScriptSession::spawn(globals, limits, tokio::runtime::Handle::current()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_inputs_value_is_that_of_its_last_statement() {
    let session = session();
    for (code, expected) in [
        // A Promise is awaited.
        ("echo.say(1)", json!({ "said": 1 })),
        ("const said = await echo.say(2); said.said + 1", json!(3)),
        (
            "if (said.said === 2) { 'two' } else { 'other' }",
            json!("two"),
        ),
        (
            "try { await echo.fail() } catch (e) { e.message }",
            json!("nope"),
        ),
        ("return 5; 6", json!(5)),
        ("for (const n of [1, 2]) n", Value::Null),
        ("let declared = 1", Value::Null),
    ] {
        assert_eq!(value(&session, code).await, expected, "{code}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn calls_made_together_are_in_flight_together() {
    let session = session_with_room(
        2,
        Limits {
            host_call_timeout: Duration::from_millis(300),
            ..Limits::default()
        },
    );
    // Two meet only while both are in the room.
    assert_eq!(
        value(
            &session,
            "(await Promise.all([room.meet(), room.meet()])).length"
        )
        .await,
        json!(2)
    );
    // One awaited alone waits for a second that is never made.
    assert_eq!(
        value(
            &session,
            "try { await room.meet() } catch (e) { e.message }"
        )
        .await,
        json!("the call timed out")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_more_calls_are_in_flight_than_the_limit() {
    let meet = "try { await Promise.all([room.meet(), room.meet(), room.meet()]); 'met' } \
                catch (e) { e.message }";
    let limits = Limits {
        host_call_timeout: Duration::from_millis(300),
        ..Limits::default()
    };
    assert_eq!(
        value(&session_with_room(3, limits), meet).await,
        json!("met")
    );
    // The third waits for a place until the first two gave up.
    let two = Limits {
        parallel_host_calls: 2,
        ..limits
    };
    assert_eq!(
        value(&session_with_room(3, two), meet).await,
        json!("the call timed out")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_that_was_not_awaited_ends_with_its_input() {
    let session = session();
    assert_eq!(
        value(&session, "new FileVFD('/m/late.txt').write('kept'); 1").await,
        json!(1)
    );
    assert_eq!(
        value(&session, "await new FileVFD('/m/late.txt').readText()").await,
        json!("kept")
    );
    // Its failure is the input's, unless the script handles it.
    assert_eq!(
        run(&session, "echo.fail(); 1").await.result,
        Err(ScriptError::Thrown(
            "Error: nope\n    at fail (native)\n    at <main> (eval at :1:10)\n    \
             in a Promise the script did not await"
                .to_owned()
        ))
    );
    assert_eq!(
        value(&session, "echo.fail().catch(() => 0); 1").await,
        json!(1)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_promise_is_refused_where_a_value_is_needed() {
    let session = session();
    let awaited = "TypeError: a Promise is not a value: await it first";
    assert_eq!(
        run(&session, "print('p', echo.say(1))").await.result,
        Err(ScriptError::Thrown(format!(
            "Error: the value of `p` is not JSON: {awaited}\n    at <main> (eval at :1:6)"
        )))
    );
    assert_eq!(
        run(&session, "[echo.say(1)]").await.result,
        Err(ScriptError::Thrown(format!(
            "the result is not JSON: {awaited}"
        )))
    );
    assert_eq!(
        value(
            &session,
            "try { await echo.say({ later: echo.say(1) }) } catch (e) { e.message }"
        )
        .await,
        json!("a Promise cannot be passed to a host call: await it first")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_error_says_where_in_the_input_it_is() {
    let session = session();
    for (code, expected) in [
        (
            "function g() { throw new Error('in g') }\n\ng()",
            "Error: in g\n    at g (eval at :1:22)\n    at <main> (eval at :3:2)",
        ),
        // A failed call says where it was made.
        (
            "await echo.say(1);\nawait echo.fail()",
            "Error: nope\n    at fail (native)\n    at <main> (eval at :2:16)",
        ),
        (
            "const h = async () => { await null; return echo.fail() };\nawait h()",
            "Error: nope\n    at fail (native)\n    at h (eval at :1:53)",
        ),
        (
            "await Object.create(FileVFD.prototype).read()",
            "TypeError: not a FileVFD\n    at read (native)\n    at <main> (eval at :1:44)",
        ),
        ("throw 'x'", "\"x\""),
    ] {
        assert_eq!(
            run(&session, code).await.result,
            Err(ScriptError::Thrown(expected.to_owned())),
            "{code}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_past_the_inputs_count_is_rejected() {
    let session = session_with(Limits {
        host_calls_per_eval: 1,
        ..Limits::default()
    });
    assert_eq!(
        value(
            &session,
            "await echo.say(1); try { await echo.say(2) } catch (e) { e.message }"
        )
        .await,
        json!("too many host calls")
    );
    // The next input counts anew.
    assert_eq!(value(&session, "(await echo.say(3)).said").await, json!(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_input_that_never_ends_is_answered() {
    let session = session();
    for code in [
        "await new Promise(() => {})",
        // What a script cannot catch is dropped after an `await`.
        "await null; while (true) {}",
    ] {
        assert_eq!(
            run(&session, code).await.result,
            Err(ScriptError::Stalled),
            "{code}"
        );
    }
    assert_eq!(value(&session, "1 + 1").await, json!(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_input_is_stopped_when_its_time_is_over() {
    let session = session_with_room(
        // More than the inputs below ever have in it.
        8,
        Limits {
            eval_timeout: Duration::from_millis(300),
            ..Limits::default()
        },
    );
    value(&session, "var kept = 1").await;
    for code in [
        // It keeps calling the host,
        "while (true) await room.nap()",
        // waits for a call that does not end,
        "await room.meet()",
        // has one in flight that it does not wait for,
        "room.meet(); 1",
        // or keeps queueing what runs next.
        "const spin = () => Promise.resolve().then(spin); spin(); 1",
    ] {
        let started = Instant::now();
        assert_eq!(
            run(&session, code).await.result,
            Err(ScriptError::Limit("time")),
            "{code}"
        );
        // Long before the call itself would give up.
        assert!(started.elapsed() < Duration::from_secs(3), "{code}");
    }
    // The session goes on with what it had.
    assert_eq!(value(&session, "kept").await, json!(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_calls_are_given_and_answer_is_not_the_sessions_memory() {
    let session = session_with(Limits {
        max_memory_bytes: 64 * 1024 * 1024,
        ..Limits::default()
    });
    // 96 MiB go to the host and as much comes back: were either counted
    // and never freed, the session would be over its limit.
    for _ in 0..3 {
        assert_eq!(
            value(
                &session,
                "const text = 'x'.repeat(4096); let said = 0; \
                 for (let round = 0; round < 500; round++) { \
                     const all = await Promise.all( \
                         Array.from({ length: 16 }, () => echo.say(text))); \
                     said += all.length } \
                 said"
            )
            .await,
            json!(8000)
        );
    }
}
