//! The runner's built-in `bdinfo` tool: reads a Blu-ray folder with
//! `bdinfo-rs-core` and writes `disc.json` (and, for a full scan,
//! `BDINFO.txt`, the classic report). Runs inside the sandbox like any
//! other tool, writing into `out/`.

use bdinfo_rs_core::bdrom::disc::{BdRom, ScanMode, ScanObservers, ScanOptions, ScanProgress};
use bdinfo_rs_core::bdrom::order::{normalize_playlist_name, selection_stream_files};
use bdinfo_rs_core::error::BdError;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Why the tool failed.
#[derive(Debug, thiserror::Error)]
pub enum BdinfoError {
    #[error("reading the disc failed: {0}")]
    Scan(#[from] BdError),
    #[error("writing the result failed: {0}")]
    Write(#[from] std::io::Error),
    #[error("encoding the result failed: {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug, Serialize)]
struct Disc {
    label: String,
    title: Option<String>,
    size_bytes: u64,
    uhd: bool,
    three_d: bool,
    aacs_encrypted: bool,
    playlists: Vec<Playlist>,
    errors: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Playlist {
    name: String,
    length_seconds: f64,
    size_bytes: u64,
    chapters_seconds: Vec<f64>,
    clips: Vec<Clip>,
    streams: Vec<Stream>,
}

#[derive(Debug, Serialize)]
struct Clip {
    name: String,
    start_seconds: f64,
    length_seconds: f64,
    size_bytes: u64,
    angle: i32,
}

#[derive(Debug, Serialize)]
struct Stream {
    pid: u16,
    kind: &'static str,
    codec: String,
    description: String,
    language: String,
    channels: i32,
    sample_rate: i32,
    bit_depth: i32,
    bitrate: i64,
}

/// `bdrom` and the scan's `errors` as `disc.json` states them.
fn disc(bdrom: &BdRom, errors: &[String]) -> Disc {
    Disc {
        label: bdrom.volume_label.clone(),
        title: bdrom.disc_title.clone(),
        size_bytes: bdrom.size,
        uhd: bdrom.is_uhd,
        three_d: bdrom.is_3d,
        aacs_encrypted: bdrom.is_aacs_encrypted,
        playlists: bdrom
            .playlists
            .iter()
            .map(|playlist| Playlist {
                name: playlist.name.clone(),
                length_seconds: playlist.total_length,
                size_bytes: playlist.file_size,
                chapters_seconds: playlist
                    .chapters
                    .iter()
                    .map(|chapter| chapter.time_in)
                    .collect(),
                clips: playlist
                    .clips
                    .iter()
                    .map(|clip| Clip {
                        name: clip.name.clone(),
                        start_seconds: clip.relative_time_in,
                        length_seconds: clip.length,
                        size_bytes: clip.file_size,
                        angle: clip.angle_index,
                    })
                    .collect(),
                streams: playlist
                    .streams
                    .iter()
                    .map(|stream| {
                        let kind = stream.stream_type;
                        Stream {
                            pid: stream.pid.get(),
                            kind: if kind.is_video() {
                                "video"
                            } else if kind.is_audio() {
                                "audio"
                            } else if kind.is_graphics() || kind.is_text() {
                                "subtitle"
                            } else {
                                "other"
                            },
                            codec: stream.codec_short_name.clone(),
                            description: stream.description.clone(),
                            language: stream.language_code.clone(),
                            channels: stream.channel_count,
                            sample_rate: stream.sample_rate,
                            bit_depth: stream.bit_depth,
                            bitrate: stream.bitrate,
                        }
                    })
                    .collect(),
            })
            .collect(),
        errors: errors.to_vec(),
    }
}

/// Read the disc at `disc_path` and write the result into `out`: the
/// structure only, or with `full` every stream measured (only those of
/// `playlists` when any are named).
pub fn run(
    disc_path: &Path,
    full: bool,
    playlists: &[String],
    out: &Path,
) -> Result<(), BdinfoError> {
    let report = bdinfo_rs_core::scan::open_folder(
        disc_path,
        ScanMode::Metadata,
        ScanOptions::default(),
        None,
        ScanObservers::none(),
    )?;
    let report = if full {
        let named: Vec<String> = playlists
            .iter()
            .map(|name| normalize_playlist_name(name))
            .collect();
        let files =
            (!named.is_empty()).then(|| selection_stream_files(&report.bdrom.playlists, &named));
        let mut last = Instant::now();
        let mut progress = |progress: ScanProgress<'_>| {
            if last.elapsed() >= Duration::from_secs(1) {
                last = Instant::now();
                eprintln!(
                    "scanning {}: {} of {} bytes",
                    progress.file, progress.done, progress.total
                );
            }
        };
        let cancel = AtomicBool::new(false);
        bdinfo_rs_core::scan::open_folder(
            disc_path,
            ScanMode::Full,
            ScanOptions::default(),
            files.as_ref(),
            ScanObservers::new(&mut progress, &cancel),
        )?
    } else {
        report
    };
    let errors: Vec<String> = report.errors.iter().map(ToString::to_string).collect();
    std::fs::create_dir_all(out)?;
    std::fs::write(
        out.join("disc.json"),
        serde_json::to_vec_pretty(&disc(&report.bdrom, &errors))?,
    )?;
    if full {
        std::fs::write(
            out.join("BDINFO.txt"),
            bdinfo_rs_core::report::text::render(&report.bdrom, &report.errors),
        )?;
    }
    Ok(())
}
