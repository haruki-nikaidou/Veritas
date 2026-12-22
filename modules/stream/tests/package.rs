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

/// A test picture.
const PICTURE: &str = "testsrc2=d=3:s=320x180:r=24";

/// A three-second Matroska file of `picture` in `video_codec` and FLAC audio.
fn make_video(dir: &Path, picture: &str, video_codec: &[&str]) -> PathBuf {
    let file = dir.join("in.mkv");
    let status = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(["-f", "lavfi", "-i", picture])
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
    let source = make_video(&dir.0, PICTURE, &["-c:v", "libsvtav1", "-preset", "12"]);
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
    assert!(packaged.thumbnail);
    for file in [
        "video.m4s",
        "video.m3u8",
        "audio-0.m4s",
        "audio-0.m3u8",
        "thumbnail.jpg",
    ] {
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

/// The size of the image `file`, and the mean brightness of its pixels.
fn picture_of(file: &Path) -> (String, u8) {
    let run = |program: &str, arguments: &[&str]| {
        let output = std::process::Command::new(program)
            .args(["-v", "error"])
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success());
        output.stdout
    };
    let file = file.to_str().unwrap();
    let size = run(
        "ffprobe",
        &[
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
            file,
        ],
    );
    let mean = run(
        "ffmpeg",
        &[
            "-i",
            file,
            "-vf",
            "scale=1:1:flags=area,format=gray",
            "-f",
            "rawvideo",
            "pipe:1",
        ],
    );
    (String::from_utf8(size).unwrap().trim().to_owned(), mean[0])
}

#[tokio::test]
#[ignore = "needs ffmpeg with libsvtav1"]
async fn the_thumbnail_is_the_first_frame_that_is_not_blank() {
    let encoder = ["-c:v", "libsvtav1", "-preset", "12"];
    // Black until 1.6 s, white until 2.2 s, then a picture, with one key
    // frame a second: 80 percent into it is the first frame to take.
    let dir = TempDir::new();
    let late = "testsrc2=d=3:s=320x180:r=24,drawbox=c=black:t=fill:enable='lt(t,1.6)',\
                drawbox=c=white:t=fill:enable='between(t,1.6,2.2)'";
    let source = make_video(&dir.0, late, &encoder);
    let out = dir.0.join("out");
    assert!(package(&source, &out, &|_| {}).await.unwrap().thumbnail);
    let (size, brightness) = picture_of(&out.join("thumbnail.jpg"));
    assert_eq!(size, "640,360");
    assert!((40..215).contains(&brightness), "{brightness}");

    // Near-black noise all along: no frame, and none is left to upload.
    for blank in [
        "color=c=black:d=3:s=320x180:r=24,noise=alls=8:allf=t",
        "color=c=white:d=3:s=320x180:r=24",
    ] {
        let dir = TempDir::new();
        let source = make_video(&dir.0, blank, &encoder);
        let out = dir.0.join("out");
        assert!(!package(&source, &out, &|_| {}).await.unwrap().thumbnail);
        assert!(!out.join("thumbnail.jpg").exists());
        assert!(out.join("video.m4s").is_file());
    }
}

#[tokio::test]
#[ignore = "needs ffmpeg"]
async fn another_video_codec_is_refused() {
    let dir = TempDir::new();
    let source = make_video(&dir.0, PICTURE, &["-c:v", "mpeg4"]);
    let rejected = package(&source, &dir.0.join("out"), &|_| {})
        .await
        .unwrap_err();
    assert_eq!(
        rejected,
        Rejected::Refused(Refusal::VideoCodec, "mpeg4".to_owned())
    );
}
