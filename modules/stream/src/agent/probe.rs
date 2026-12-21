//! What a submitted file is: its container from its first bytes, its
//! streams from ffprobe, and whether the platform takes it.

use crate::model::{
    Chapter, MAX_AUDIO_TRACKS, MAX_CHAPTERS, MAX_KEY_FRAME_SECONDS, Refusal, Track, TrackKind,
};
use serde::Deserialize;

/// The longest track name kept, in characters.
const MAX_NAME_CHARS: usize = 100;
/// The longest chapter title kept, in characters.
const MAX_CHAPTER_TITLE_CHARS: usize = 200;
/// The longest language tag kept, in characters.
const MAX_LANGUAGE_CHARS: usize = 35;

/// The containers the platform takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Matroska,
    Mp4,
}

impl Container {
    /// The ffmpeg demuxer, always forced with `-f` so ffmpeg never picks a
    /// playlist or script demuxer for a submitted file.
    pub fn demuxer(self) -> &'static str {
        match self {
            Self::Matroska => "matroska",
            Self::Mp4 => "mov",
        }
    }
}

/// The container `head`, the file's first bytes, starts; `None` for
/// anything else.
pub fn sniff(head: &[u8]) -> Option<Container> {
    if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some(Container::Matroska);
    }
    (head.get(4..8) == Some(b"ftyp".as_slice())).then_some(Container::Mp4)
}

/// What `ffprobe -show_format -show_streams -show_chapters -of json`
/// prints, the fields used.
#[derive(Debug, Default, Deserialize)]
pub struct Probe {
    #[serde(default)]
    pub format: Format,
    #[serde(default)]
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub chapters: Vec<ProbeChapter>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Format {
    /// Seconds, as a decimal string.
    pub duration: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Stream {
    pub index: u32,
    pub codec_type: Option<String>,
    pub codec_name: Option<String>,
    pub profile: Option<String>,
    pub level: Option<i64>,
    pub pix_fmt: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub channels: Option<u32>,
    #[serde(default)]
    pub disposition: Disposition,
    #[serde(default)]
    pub tags: Tags,
}

#[derive(Debug, Default, Deserialize)]
pub struct Disposition {
    #[serde(default)]
    pub attached_pic: i64,
}

#[derive(Debug, Default, Deserialize)]
pub struct Tags {
    #[serde(alias = "LANGUAGE")]
    pub language: Option<String>,
    #[serde(alias = "TITLE")]
    pub title: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ProbeChapter {
    /// Seconds, as a decimal string.
    pub start_time: Option<String>,
    #[serde(default)]
    pub tags: Tags,
}

/// How a file is split, and what is told of it once split (sizes and bit
/// rates are filled after the split).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The video stream's index in the file.
    pub video_index: u32,
    /// The audio streams' indexes in the file, by position.
    pub audio_indexes: Vec<u32>,
    pub video: Track,
    pub audio: Vec<Track>,
    pub duration_ms: u64,
    pub chapters: Vec<Chapter>,
}

/// The plan for `probe`, or why the file is refused and the refusal's
/// detail.
pub fn plan(probe: &Probe) -> Result<Plan, (Refusal, String)> {
    let videos: Vec<&Stream> = probe
        .streams
        .iter()
        .filter(|stream| stream.codec_type.as_deref() == Some("video"))
        .filter(|stream| stream.disposition.attached_pic == 0)
        .collect();
    let video = match videos.as_slice() {
        [] => return Err((Refusal::NoVideo, String::new())),
        [video] => *video,
        many => return Err((Refusal::ManyVideos, many.len().to_string())),
    };
    let video_codec = video.codec_name.as_deref().unwrap_or_default();
    if video_codec != "av1" {
        return Err((Refusal::VideoCodec, video_codec.to_owned()));
    }
    let audios: Vec<&Stream> = probe
        .streams
        .iter()
        .filter(|stream| stream.codec_type.as_deref() == Some("audio"))
        .collect();
    if audios.is_empty() {
        return Err((Refusal::NoAudio, String::new()));
    }
    if audios.len() > MAX_AUDIO_TRACKS {
        return Err((Refusal::TooManyAudio, audios.len().to_string()));
    }
    if let Some(odd) = audios
        .iter()
        .map(|audio| audio.codec_name.as_deref().unwrap_or_default())
        .find(|codec| !matches!(*codec, "flac" | "aac" | "opus"))
    {
        return Err((Refusal::AudioCodec, odd.to_owned()));
    }
    let Some(duration_ms) = probe.format.duration.as_deref().and_then(milliseconds) else {
        return Err((Refusal::Unreadable, String::new()));
    };
    if duration_ms == 0 {
        return Err((Refusal::Unreadable, String::new()));
    }

    let video_track = Track {
        kind: TrackKind::Video,
        position: 0,
        codec: "av1".to_owned(),
        codec_string: av1_codec_string(
            video.profile.as_deref(),
            video.level,
            video.pix_fmt.as_deref(),
        ),
        language: language(&video.tags),
        name: name(&video.tags),
        channels: 0,
        width: video.width.unwrap_or(0),
        height: video.height.unwrap_or(0),
        bits_per_second: 0,
        size_bytes: 0,
    };
    let audio = audios
        .iter()
        .zip(0_u32..)
        .map(|(stream, position)| {
            let codec = stream.codec_name.clone().unwrap_or_default();
            Track {
                kind: TrackKind::Audio,
                position,
                codec_string: audio_codec_string(&codec, stream.profile.as_deref()),
                codec,
                language: language(&stream.tags),
                name: name(&stream.tags),
                channels: stream.channels.unwrap_or(0),
                width: 0,
                height: 0,
                bits_per_second: 0,
                size_bytes: 0,
            }
        })
        .collect();
    let chapters = probe
        .chapters
        .iter()
        .take(MAX_CHAPTERS)
        .map(|chapter| Chapter {
            start_ms: chapter
                .start_time
                .as_deref()
                .and_then(milliseconds)
                .unwrap_or(0),
            title: chapter
                .tags
                .title
                .as_deref()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_CHAPTER_TITLE_CHARS)
                .collect(),
        })
        .collect();
    Ok(Plan {
        video_index: video.index,
        audio_indexes: audios.iter().map(|audio| audio.index).collect(),
        video: video_track,
        audio,
        duration_ms,
        chapters,
    })
}

/// `seconds`, a decimal string, in whole milliseconds; `None` when it is
/// not a number or is negative.
fn milliseconds(seconds: &str) -> Option<u64> {
    let seconds: f64 = seconds.trim().parse().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    // At most `u64::MAX`: the cast saturates.
    Some((seconds * 1000.0).round() as u64)
}

/// The language tag when it looks like one, else empty.
fn language(tags: &Tags) -> String {
    let language = tags.language.as_deref().unwrap_or_default();
    let fits = !language.is_empty()
        && language.len() <= MAX_LANGUAGE_CHARS
        && language
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    if fits {
        language.to_owned()
    } else {
        String::new()
    }
}

/// The title tag without control characters and `"`, cut to 100
/// characters.
fn name(tags: &Tags) -> String {
    tags.title
        .as_deref()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control() && *c != '"')
        .take(MAX_NAME_CHARS)
        .collect()
}

/// The RFC 6381 codec string of an AV1 stream: `av01.<P>.<LL>M.<DD>`.
pub fn av1_codec_string(
    profile: Option<&str>,
    level: Option<i64>,
    pix_fmt: Option<&str>,
) -> String {
    let profile = match profile {
        Some("High") => 1,
        Some("Professional") => 2,
        _ => 0,
    };
    let level = match level {
        Some(level) if level >= 0 => level.min(99),
        _ => 8,
    };
    let pix_fmt = pix_fmt.unwrap_or_default();
    let depth = if pix_fmt.contains("10") {
        "10"
    } else if pix_fmt.contains("12") {
        "12"
    } else {
        "08"
    };
    format!("av01.{profile}.{level:02}M.{depth}")
}

/// The RFC 6381 codec string of an accepted audio stream.
pub fn audio_codec_string(codec: &str, profile: Option<&str>) -> String {
    match codec {
        "flac" => "fLaC",
        "opus" => "Opus",
        _ => match profile {
            Some("HE-AAC") => "mp4a.40.5",
            Some("HE-AACv2") => "mp4a.40.29",
            _ => "mp4a.40.2",
        },
    }
    .to_owned()
}

/// The longest distance in seconds between consecutive key frames, or from
/// the last key frame to the last packet, over the `<pts>,<flags>` lines of
/// `ffprobe -show_entries packet=pts_time,flags -of csv=p=0`; `None`
/// without a key frame.
pub fn longest_key_frame_gap(csv: &str) -> Option<f64> {
    let mut keys = Vec::new();
    let mut last = f64::NEG_INFINITY;
    for line in csv.lines() {
        let mut fields = line.trim().split(',');
        let (Some(pts), Some(flags)) = (fields.next(), fields.next()) else {
            continue;
        };
        let Ok(pts) = pts.parse::<f64>() else {
            continue;
        };
        if !pts.is_finite() {
            continue;
        }
        last = last.max(pts);
        if flags.contains('K') {
            keys.push(pts);
        }
    }
    keys.sort_by(f64::total_cmp);
    let first = *keys.first()?;
    let mut gap = 0.0_f64;
    let mut previous = first;
    for &key in &keys {
        gap = gap.max(key - previous);
        previous = key;
    }
    Some(gap.max(last - previous))
}

/// Whether the key frames of `csv` allow the split; the refusal's detail
/// when they do not.
pub fn check_key_frames(csv: &str) -> Result<(), (Refusal, String)> {
    match longest_key_frame_gap(csv) {
        Some(gap) if gap <= MAX_KEY_FRAME_SECONDS => Ok(()),
        Some(gap) => Err((Refusal::KeyFrames, format!("{gap:.1}"))),
        None => Err((Refusal::KeyFrames, "0".to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(index: u32, codec_type: &str, codec_name: &str) -> Stream {
        Stream {
            index,
            codec_type: Some(codec_type.to_owned()),
            codec_name: Some(codec_name.to_owned()),
            ..Stream::default()
        }
    }

    fn probe(streams: Vec<Stream>) -> Probe {
        Probe {
            format: Format {
                duration: Some("12.345".to_owned()),
            },
            streams,
            chapters: Vec::new(),
        }
    }

    #[test]
    fn containers_are_told_by_their_first_bytes() {
        assert_eq!(
            sniff(&[0x1A, 0x45, 0xDF, 0xA3, 0x01, 0x00]),
            Some(Container::Matroska)
        );
        assert_eq!(
            sniff(b"\x00\x00\x00\x20ftypisom\x00\x00"),
            Some(Container::Mp4)
        );
        assert_eq!(sniff(b"#EXTM3U\n#EXT-X-VERSION:7"), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn files_are_planned_or_refused() {
        let refused = |streams: Vec<Stream>| plan(&probe(streams)).err();
        assert_eq!(
            refused(vec![stream(0, "video", "h264"), stream(1, "audio", "flac")]),
            Some((Refusal::VideoCodec, "h264".to_owned()))
        );
        assert_eq!(
            refused(vec![stream(0, "video", "av1"), stream(1, "audio", "dts")]),
            Some((Refusal::AudioCodec, "dts".to_owned()))
        );
        assert_eq!(
            refused(vec![
                stream(0, "video", "av1"),
                stream(1, "video", "av1"),
                stream(2, "audio", "flac"),
            ]),
            Some((Refusal::ManyVideos, "2".to_owned()))
        );
        assert_eq!(
            refused(vec![stream(0, "audio", "flac")]),
            Some((Refusal::NoVideo, String::new()))
        );
        assert_eq!(
            refused(vec![stream(0, "video", "av1")]),
            Some((Refusal::NoAudio, String::new()))
        );
        let nine = std::iter::once(stream(0, "video", "av1"))
            .chain((1..=9).map(|index| stream(index, "audio", "opus")))
            .collect();
        assert_eq!(refused(nine), Some((Refusal::TooManyAudio, "9".to_owned())));

        let mut cover = stream(1, "video", "mjpeg");
        cover.disposition.attached_pic = 1;
        let mut audio = stream(2, "audio", "flac");
        audio.channels = Some(2);
        audio.tags.language = Some("jpn".to_owned());
        audio.tags.title = Some("Main \"stereo\"\n".to_owned());
        let mut accepted = probe(vec![
            stream(0, "video", "av1"),
            cover,
            audio,
            stream(3, "subtitle", "hdmv_pgs_subtitle"),
        ]);
        accepted.chapters = vec![ProbeChapter {
            start_time: Some("61.5".to_owned()),
            tags: Tags {
                language: None,
                title: Some("Opening".to_owned()),
            },
        }];
        let planned = plan(&accepted).unwrap();
        assert_eq!(planned.video_index, 0);
        assert_eq!(planned.audio_indexes, vec![2]);
        assert_eq!(planned.audio.len(), 1);
        assert_eq!(planned.audio[0].codec_string, "fLaC");
        assert_eq!(planned.audio[0].language, "jpn");
        assert_eq!(planned.audio[0].name, "Main stereo");
        assert_eq!(planned.audio[0].channels, 2);
        assert_eq!(planned.duration_ms, 12345);
        assert_eq!(
            planned.chapters,
            vec![Chapter {
                start_ms: 61500,
                title: "Opening".to_owned()
            }]
        );

        let mut no_duration = probe(vec![stream(0, "video", "av1"), stream(1, "audio", "aac")]);
        no_duration.format.duration = None;
        assert_eq!(
            plan(&no_duration).err(),
            Some((Refusal::Unreadable, String::new()))
        );
    }

    #[test]
    fn codec_strings_follow_rfc_6381() {
        assert_eq!(
            av1_codec_string(Some("Main"), Some(8), Some("yuv420p10le")),
            "av01.0.08M.10"
        );
        assert_eq!(
            av1_codec_string(Some("High"), Some(13), Some("yuv444p12le")),
            "av01.1.13M.12"
        );
        assert_eq!(
            av1_codec_string(Some("Professional"), None, Some("yuv420p")),
            "av01.2.08M.08"
        );
        assert_eq!(av1_codec_string(None, Some(-99), None), "av01.0.08M.08");
        assert_eq!(audio_codec_string("flac", None), "fLaC");
        assert_eq!(audio_codec_string("opus", None), "Opus");
        assert_eq!(audio_codec_string("aac", Some("LC")), "mp4a.40.2");
        assert_eq!(audio_codec_string("aac", Some("HE-AAC")), "mp4a.40.5");
        assert_eq!(audio_codec_string("aac", Some("HE-AACv2")), "mp4a.40.29");
    }

    #[test]
    fn key_frame_gaps_are_measured() {
        assert_eq!(
            longest_key_frame_gap("0,K__\n6.715,K__\n13.43,K__\n14.0,___\n"),
            Some(6.715)
        );
        assert_eq!(longest_key_frame_gap("0,K__\n12.5,___\n"), Some(12.5));
        assert_eq!(longest_key_frame_gap("0,___\n1,___\n"), None);
        assert_eq!(check_key_frames("0,K__\n6.715,K__\n"), Ok(()));
        assert_eq!(
            check_key_frames("0,K__\n12.5,___\n"),
            Err((Refusal::KeyFrames, "12.5".to_owned()))
        );
        assert_eq!(
            check_key_frames(""),
            Err((Refusal::KeyFrames, "0".to_owned()))
        );
    }
}
