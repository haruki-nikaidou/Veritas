//! The ffmpeg command line that splits a file into byte-range fMP4 HLS by
//! copying: one playlist and one `.m4s` per track.

use super::probe::{Container, Plan};
use crate::model::{SEGMENT_SECONDS, TrackKind, track_file};
use std::ffi::OsString;
use std::path::Path;

/// ffmpeg's arguments to split `source` into `out`: `video.m3u8` and
/// `audio-<position>.m3u8`, each beside the `.m4s` it names.
pub fn arguments(container: Container, source: &Path, out: &Path, plan: &Plan) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "-nostdin",
        "-hide_banner",
        "-v",
        "error",
        "-f",
        container.demuxer(),
        "-i",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    arguments.push(source.as_os_str().to_owned());
    output(
        &mut arguments,
        plan.video_index,
        "single_file+independent_segments",
        &out.join(format!("{}.m3u8", track_file(TrackKind::Video, 0))),
    );
    for (index, track) in plan.audio_indexes.iter().zip(&plan.audio) {
        output(
            &mut arguments,
            *index,
            "single_file",
            &out.join(format!(
                "{}.m3u8",
                track_file(TrackKind::Audio, track.position)
            )),
        );
    }
    arguments
}

/// One HLS output of the stream `index`, copied.
fn output(arguments: &mut Vec<OsString>, index: u32, flags: &str, playlist: &Path) {
    let map = format!("0:{index}");
    let segment = SEGMENT_SECONDS.to_string();
    arguments.extend(
        [
            "-map",
            map.as_str(),
            "-c",
            "copy",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-f",
            "hls",
            "-hls_time",
            segment.as_str(),
            "-hls_playlist_type",
            "vod",
            "-hls_segment_type",
            "fmp4",
            "-hls_flags",
            flags,
        ]
        .into_iter()
        .map(OsString::from),
    );
    arguments.push(playlist.as_os_str().to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn track(kind: TrackKind, position: u32, codec: &str) -> Track {
        Track {
            kind,
            position,
            codec: codec.to_owned(),
            codec_string: String::new(),
            language: String::new(),
            name: String::new(),
            channels: 0,
            width: 0,
            height: 0,
            bits_per_second: 0,
            size_bytes: 0,
        }
    }

    #[test]
    fn every_track_is_copied_into_its_own_playlist() {
        let plan = Plan {
            video_index: 0,
            audio_indexes: vec![2, 3],
            video: track(TrackKind::Video, 0, "av1"),
            audio: vec![
                track(TrackKind::Audio, 0, "flac"),
                track(TrackKind::Audio, 1, "opus"),
            ],
            duration_ms: 1000,
            chapters: Vec::new(),
        };
        let arguments = arguments(
            Container::Matroska,
            Path::new("/w/source"),
            Path::new("/w/out"),
            &plan,
        );
        let line = arguments
            .iter()
            .map(|argument| argument.to_str().unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        let hls = "-c copy -map_metadata -1 -map_chapters -1 -f hls -hls_time 6 \
                   -hls_playlist_type vod -hls_segment_type fmp4 -hls_flags";
        assert_eq!(
            line,
            format!(
                "-nostdin -hide_banner -v error -f matroska -i /w/source \
                 -map 0:0 {hls} single_file+independent_segments /w/out/video.m3u8 \
                 -map 0:2 {hls} single_file /w/out/audio-0.m3u8 \
                 -map 0:3 {hls} single_file /w/out/audio-1.m3u8"
            )
        );
    }
}
