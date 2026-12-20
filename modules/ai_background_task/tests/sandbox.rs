//! The sandbox around real tools. Needs `bwrap`, `ffmpeg` and `ffprobe` on
//! `PATH`, so every test is ignored by default:
//!
//! ```sh
//! VERITAS_TEST_DISC=/path/to/a/bluray/folder nix shell nixpkgs#bubblewrap -c \
//!   cargo test -p ai_background_task --features runner --test sandbox -- --ignored
//! ```

#![cfg(feature = "runner")]

use ai_background_task::runner::{bdinfo, sandbox};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use uuid::Uuid;

/// `name`'s path through `PATH`, resolved to the real file.
fn program(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .map(|found| std::fs::canonicalize(found).unwrap())
        .unwrap_or_else(|| panic!("{name} is not on PATH"))
}

/// A task directory with `in/` and `out/`, removed on drop.
struct TaskDir(PathBuf);

impl TaskDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("veritas-sandbox-{}", Uuid::now_v7()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        std::fs::create_dir_all(dir.join("out")).unwrap();
        Self(dir)
    }
}

impl Drop for TaskDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(tool: &Path, args: &[&str], dir: &TaskDir) -> Output {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    Command::new(program("bwrap"))
        .args(sandbox::arguments(tool, &args, &dir.0, &[]))
        .output()
        .unwrap()
}

#[test]
#[ignore = "needs bwrap, ffmpeg and ffprobe"]
fn a_tool_sees_only_its_directory() {
    let dir = TaskDir::new();
    let outside = std::env::temp_dir().join(format!("veritas-outside-{}.txt", Uuid::now_v7()));
    std::fs::write(&outside, "secret").unwrap();
    let output = run(
        &program("ffprobe"),
        &["-v", "error", outside.to_str().unwrap()],
        &dir,
    );
    std::fs::remove_file(&outside).unwrap();
    assert!(!output.status.success());
}

#[test]
#[ignore = "needs bwrap, ffmpeg and ffprobe"]
fn ffmpeg_writes_into_out() {
    let dir = TaskDir::new();
    let output = run(
        &program("ffmpeg"),
        &[
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=64x64:rate=10",
            "out/a.mkv",
        ],
        &dir,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.0.join("out/a.mkv").is_file());
}

#[test]
#[ignore = "needs bwrap, ffmpeg and ffprobe"]
fn the_tool_has_no_network() {
    let dir = TaskDir::new();
    // A server on the host's loopback: outside the sandbox, ffprobe would
    // reach it.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    let output = run(&program("ffprobe"), &["-v", "error", &url], &dir);
    assert!(!output.status.success());
    // The sandbox's loopback is its own: nothing arrived here.
    let arrived = listener.accept();
    assert!(
        matches!(&arrived, Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "{arrived:?}"
    );
}

#[test]
#[ignore = "needs a Blu-ray folder in VERITAS_TEST_DISC"]
fn bdinfo_reads_a_disc() {
    let Some(disc) = std::env::var_os("VERITAS_TEST_DISC") else {
        eprintln!("VERITAS_TEST_DISC is unset; nothing to read");
        return;
    };
    let dir = TaskDir::new();
    let out = dir.0.join("out");
    bdinfo::run(Path::new(&disc), false, &[], &out).unwrap();
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("disc.json")).unwrap()).unwrap();
    let playlists = json["playlists"].as_array().unwrap();
    for playlist in playlists {
        let clips: Vec<_> = playlist["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|clip| {
                (
                    clip["name"].as_str().unwrap().to_owned(),
                    clip["length_seconds"].as_f64().unwrap(),
                )
            })
            .collect();
        eprintln!("{}: {clips:?}", playlist["name"]);
    }
    assert!(
        playlists
            .iter()
            .any(|playlist| !playlist["clips"].as_array().unwrap().is_empty()),
        "{json:#}"
    );
}
