//! The sandbox around real tools, and jobs run as the runner runs them.
//! Needs `bwrap`, `ffmpeg`, `ffprobe`, `mkvmerge` and `mkvextract` on
//! `PATH`, so every test is ignored by default:
//!
//! ```sh
//! VERITAS_TEST_DISC=/path/to/a/bluray/folder nix shell nixpkgs#bubblewrap -c \
//!   cargo test -p ai_background_task --features runner --test sandbox -- --ignored
//! ```

#![cfg(feature = "runner")]

use ai_background_task::model::job::Job;
use ai_background_task::runner::argv::{self, Program};
use ai_background_task::runner::{bdinfo, sandbox};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::AtomicBool;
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

/// Run `job` as the runner does: the command line built from it, in the
/// sandbox.
fn run_job(job: serde_json::Value, dir: &TaskDir) -> Output {
    let job: Job = serde_json::from_value(job).unwrap();
    job.check().unwrap();
    let (tool, args) = match &job {
        Job::Ffmpeg(job) => (Program::Ffmpeg, argv::ffmpeg(job)),
        Job::Ffprobe(job) => (Program::Ffprobe, argv::ffprobe(job)),
        Job::Mkvmerge(job) => (Program::Mkvmerge, argv::mkvmerge(job)),
        Job::Mkvextract(job) => (Program::Mkvextract, argv::mkvextract(job)),
        Job::Frames(job) => (Program::Ffmpeg, argv::frames(job)),
        Job::Bdinfo(_) => panic!("bdinfo is not a program"),
    };
    let output = Command::new(program("bwrap"))
        .args(sandbox::arguments(
            &program(tool.name()),
            &args,
            &dir.0,
            &[],
        ))
        .output()
        .unwrap();
    assert!(
        tool.ended_well(output.status.code()),
        "{args:?}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// Frames near the start, inside and in the last group of pictures of an
/// MPEG-TS clip, which has no index to seek by.
#[test]
#[ignore = "needs bwrap and ffmpeg"]
fn frames_are_taken_where_they_were_asked_for() {
    let dir = TaskDir::new();
    let input = dir.0.join("in/a");
    std::fs::create_dir_all(&input).unwrap();
    // Black for 10 seconds, then white for 10, a key frame every 2.
    let made = run(
        &program("ffmpeg"),
        &[
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:duration=20:size=192x108:rate=24,\
             drawbox=color=white:t=fill:enable='gte(t,10)'",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-g",
            "48",
            "-f",
            "mpegts",
            "out/clip.ts",
        ],
        &dir,
    );
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    std::fs::rename(dir.0.join("out/clip.ts"), input.join("00001.m2ts")).unwrap();
    let frame = |at_ms: u32, name: &str| json!({ "input": "a", "path": "00001.m2ts", "at_ms": at_ms, "name": name });
    run_job(
        json!({
            "tool": "frames",
            "frames": [
                frame(0, "start"),
                frame(9_800, "before"),
                frame(10_200, "after"),
                frame(19_500, "end"),
                frame(60_000, "past")
            ]
        }),
        &dir,
    );
    // The first pixel's brightness and the picture's width.
    let light = |name: &str| {
        let picture = format!("out/{name}.jpg");
        let raw = run(
            &program("ffmpeg"),
            &[
                "-v", "error", "-i", &picture, "-f", "rawvideo", "-pix_fmt", "gray", "-",
            ],
            &dir,
        );
        assert_eq!(raw.stdout.len(), 960 * 540, "{name}");
        raw.stdout[0]
    };
    for (name, white) in [
        ("start", false),
        ("before", false),
        ("after", true),
        ("end", true),
    ] {
        assert_eq!(light(name) > 128, white, "{name}");
    }
    assert!(!dir.0.join("out/past.jpg").exists());
}

#[test]
#[ignore = "needs bwrap, ffmpeg, ffprobe, mkvmerge and mkvextract"]
fn jobs_run_as_their_command_lines() {
    let dir = TaskDir::new();
    let input = dir.0.join("in/a");
    std::fs::create_dir_all(&input).unwrap();
    // Two MPEG-TS clips with a picture and two sounds, and a subtitle.
    let made = run(
        &program("ffmpeg"),
        &[
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=128x72:rate=24",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:duration=1",
            "-map",
            "0",
            "-map",
            "1",
            "-map",
            "2",
            "-c:v",
            "libx264",
            "-c:a",
            "ac3",
            "-f",
            "mpegts",
            "out/clip.ts",
        ],
        &dir,
    );
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    std::fs::copy(dir.0.join("out/clip.ts"), input.join("00001.m2ts")).unwrap();
    std::fs::rename(dir.0.join("out/clip.ts"), input.join("00002.m2ts")).unwrap();
    std::fs::write(
        input.join("ja.srt"),
        "1\n00:00:00,000 --> 00:00:01,000\nhello\n",
    )
    .unwrap();

    run_job(
        json!({
            "tool": "ffmpeg",
            "sources": [
                { "input": "a", "paths": ["00001.m2ts", "00002.m2ts"] },
                { "input": "a", "paths": ["ja.srt"] }
            ],
            "video": [{ "encode": {
                "encoder": { "codec": "av1", "crf": 40, "preset": 10, "variance_boost": true },
                "pixel_format": "yuv420p10le", "bt709": true
            } }],
            "audio": [
                { "stream": 1, "encode": { "encoder": { "codec": "flac" } },
                  "language": "jpn", "default": true },
                { "encode": { "encoder": { "codec": "opus", "kbps": 96 }, "channels": "stereo" },
                  "default": false }
            ],
            "subtitles": [{ "source": 1, "convert": "ass", "language": "jpn" }],
            "duration_ms": 1500,
            "container": "mkv",
            "name": "film"
        }),
        &dir,
    );
    std::fs::rename(dir.0.join("out/film.mkv"), input.join("film.mkv")).unwrap();

    let probed = run_job(
        json!({ "tool": "ffprobe", "file": { "input": "a", "path": "film.mkv" } }),
        &dir,
    );
    let probed: serde_json::Value = serde_json::from_slice(&probed.stdout).unwrap();
    let streams: Vec<(&str, Option<&str>)> = probed["streams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stream| {
            (
                stream["codec_name"].as_str().unwrap(),
                stream["tags"]["language"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        streams,
        [
            ("av1", None),
            ("flac", Some("jpn")),
            ("opus", None),
            ("ass", Some("jpn"))
        ]
    );
    assert_eq!(probed["streams"][0]["pix_fmt"], "yuv420p10le");
    assert_eq!(probed["streams"][0]["color_primaries"], "bt709");
    assert_eq!(probed["streams"][1]["disposition"]["default"], 1);
    assert_eq!(probed["streams"][2]["disposition"]["default"], 0);
    let seconds: f64 = probed["format"]["duration"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    // Longer than one clip, so the second was read; shorter than both, so
    // the output was cut.
    assert!((1.1..1.9).contains(&seconds), "{seconds}");

    run_job(
        json!({
            "tool": "mkvmerge",
            "sources": [
                { "file": { "input": "a", "path": "film.mkv" }, "audio": [1], "subtitles": [] },
                { "file": { "input": "a", "path": "ja.srt" } }
            ],
            "name": "joined"
        }),
        &dir,
    );
    std::fs::rename(dir.0.join("out/joined.mkv"), input.join("joined.mkv")).unwrap();

    run_job(
        json!({
            "tool": "mkvextract",
            "file": { "input": "a", "path": "joined.mkv" },
            "tracks": [{ "id": 2, "name": "ja.srt" }, { "id": 1, "name": "audio.flac" }]
        }),
        &dir,
    );
    let extracted = std::fs::read_to_string(dir.0.join("out/ja.srt")).unwrap();
    assert!(extracted.contains("hello"), "{extracted}");
    assert!(dir.0.join("out/audio.flac").metadata().unwrap().len() > 0);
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
    bdinfo::run(
        &bdinfo::Scan {
            disc: Path::new(&disc),
            full: false,
            playlists: &[],
            out: &out,
        },
        &mut |_| {},
        &AtomicBool::new(false),
    )
    .unwrap();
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
