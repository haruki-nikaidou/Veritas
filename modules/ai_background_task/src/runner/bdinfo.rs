//! The runner's built-in `bdinfo` tool: reads a Blu-ray folder with
//! `bdinfo-rs-core` and writes `disc.json` (and, for a full scan,
//! `BDINFO.txt`, the classic report). The runner calls it as a function, on
//! a blocking thread; it is never a program of its own.

use bdinfo_rs_core::bdrom::disc::{BdRom, ScanMode, ScanObservers, ScanOptions, ScanProgress};
use bdinfo_rs_core::bdrom::order::selection_stream_files;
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

/// What a scan reads and where its result goes.
#[derive(Debug, Clone, Copy)]
pub struct Scan<'a> {
    /// The disc folder: the one holding `BDMV`.
    pub disc: &'a Path,
    /// Measure every stream, and write the classic report too.
    pub full: bool,
    /// With `full`, measure only these playlists, by number: 1 is
    /// `00001.MPLS`. None measures all.
    pub playlists: &'a [u32],
    /// The directory `disc.json` and `BDINFO.txt` are written into.
    pub out: &'a Path,
}

/// Read the disc of `scan` and write the result. A full scan tells
/// `progress` where it is about once a second, and ends early with an error
/// once `cancel` is set.
pub fn run(
    scan: &Scan<'_>,
    progress: &mut dyn FnMut(String),
    cancel: &AtomicBool,
) -> Result<(), BdinfoError> {
    let Scan {
        disc: disc_path,
        full,
        playlists,
        out,
    } = *scan;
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
            .map(|number| format!("{number:05}.MPLS"))
            .collect();
        let files =
            (!named.is_empty()).then(|| selection_stream_files(&report.bdrom.playlists, &named));
        let mut last = Instant::now();
        let mut observe = |at: ScanProgress<'_>| {
            if last.elapsed() >= Duration::from_secs(1) {
                last = Instant::now();
                progress(format!(
                    "scanning {}: {} of {} bytes",
                    at.file, at.done, at.total
                ));
            }
        };
        bdinfo_rs_core::scan::open_folder(
            disc_path,
            ScanMode::Full,
            ScanOptions::default(),
            files.as_ref(),
            ScanObservers::new(&mut observe, cancel),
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
