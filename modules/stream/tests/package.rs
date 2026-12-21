//! The agent's checks and split on real files. Needs ffmpeg with libsvtav1:
//! `cargo test -p stream --features agent -- --ignored`.

#![cfg(feature = "agent")]

use std::path::{Path, PathBuf};
use stream::agent::{Rejected, package};
use stream::model::{Refusal, TrackKind};

/// A directory of its own under the temp dir, removed at the end.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("stream-package-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A three-second Matroska file of `video_codec` video and FLAC audio.
fn make_video(dir: &Path, video_codec: &[&str]) -> PathBuf {
    let file = dir.join("in.mkv");
    let status = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(["-f", "lavfi", "-i", "testsrc2=d=3:s=320x180:r=24"])
        .args(["-f", "lavfi", "-i", "sine=d=3"])
        .args(video_codec)
        .args(["-g", "24", "-c:a", "flac"])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    file
}

#[tokio::test]
#[ignore = "needs ffmpeg with libsvtav1"]
async fn an_av1_file_is_split_per_track() {
    let dir = TempDir::new();
    let source = make_video(&dir.0, &["-c:v", "libsvtav1", "-preset", "12"]);
    let out = dir.0.join("out");
    let packaged = package(&source, &out, &|_| {}).await.unwrap();

    let videos: Vec<_> = packaged
        .tracks
        .iter()
        .filter(|track| track.kind == TrackKind::Video)
        .collect();
    let audios: Vec<_> = packaged
        .tracks
        .iter()
        .filter(|track| track.kind == TrackKind::Audio)
        .collect();
    assert_eq!(videos.len(), 1);
    assert_eq!(audios.len(), 1);
    assert!(videos[0].codec_string.starts_with("av01."));
    assert_eq!(audios[0].codec_string, "fLaC");
    assert!(packaged.duration_ms > 2500);
    for file in ["video.m4s", "video.m3u8", "audio-0.m4s", "audio-0.m3u8"] {
        assert!(out.join(file).is_file(), "{file}");
    }
    assert_eq!(
        videos[0].size_bytes,
        std::fs::metadata(out.join("video.m4s")).unwrap().len()
    );
    let playlist = std::fs::read_to_string(out.join("video.m3u8")).unwrap();
    assert!(
        playlist.contains("#EXT-X-MAP:URI=\"video.m4s\""),
        "{playlist}"
    );
}

#[tokio::test]
#[ignore = "needs ffmpeg"]
async fn another_video_codec_is_refused() {
    let dir = TempDir::new();
    let source = make_video(&dir.0, &["-c:v", "mpeg4"]);
    let rejected = package(&source, &dir.0.join("out"), &|_| {})
        .await
        .unwrap_err();
    assert_eq!(
        rejected,
        Rejected::Refused(Refusal::VideoCodec, "mpeg4".to_owned())
    );
}
