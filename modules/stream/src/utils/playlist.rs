//! HLS playlists: the master playlist the server writes, and the agent's
//! media playlists with their media URIs replaced by signed URLs.

use crate::model::Track;
use std::fmt::Write as _;

/// The master playlist of a video with `selected` as the default audio
/// track; `None` when no track of `audio` has that position. It lists only
/// the audio tracks of the selected track's codec, by position, since a
/// player cannot switch to another codec in place. Each is named by its
/// position; the label a member reads comes with the playback.
pub fn master(video: &Track, audio: &[Track], selected: u32) -> Option<String> {
    let chosen = audio.iter().find(|track| track.position == selected)?;
    let mut listed: Vec<&Track> = audio
        .iter()
        .filter(|track| track.codec == chosen.codec)
        .collect();
    listed.sort_by_key(|track| track.position);
    let audio_bits = listed
        .iter()
        .map(|track| track.bits_per_second)
        .max()
        .unwrap_or(0);
    let mut text = String::from("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n");
    for track in &listed {
        let _ = write!(
            text,
            "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"{}\"",
            track.position
        );
        if !track.language.is_empty() {
            let _ = write!(text, ",LANGUAGE=\"{}\"", track.language);
        }
        let _ = writeln!(
            text,
            ",DEFAULT={},AUTOSELECT=YES,CHANNELS=\"{}\",URI=\"tracks/audio-{}.m3u8\"",
            if track.position == selected {
                "YES"
            } else {
                "NO"
            },
            track.channels,
            track.position
        );
    }
    let _ = writeln!(
        text,
        "#EXT-X-STREAM-INF:BANDWIDTH={},RESOLUTION={}x{},CODECS=\"{},{}\",AUDIO=\"audio\"",
        video.bits_per_second.saturating_add(audio_bits),
        video.width,
        video.height,
        video.codec_string,
        chosen.codec_string
    );
    text.push_str("tracks/video.m3u8\n");
    Some(text)
}

/// `playlist` with every media URI replaced by `media_url`: the URI lines
/// and the `URI` of `#EXT-X-MAP`. Every other line, byte ranges included,
/// is kept.
pub fn signed(playlist: &str, media_url: &str) -> String {
    let mut text = String::with_capacity(playlist.len());
    for line in playlist.lines() {
        if !line.is_empty() && !line.starts_with('#') {
            text.push_str(media_url);
        } else if line.starts_with("#EXT-X-MAP:") {
            text.push_str(&replace_uri(line, media_url));
        } else {
            text.push_str(line);
        }
        text.push('\n');
    }
    text
}

/// `line` with the value of its `URI="…"` attribute replaced by `uri`.
fn replace_uri(line: &str, uri: &str) -> String {
    const ATTRIBUTE: &str = "URI=\"";
    let Some(start) = line.find(ATTRIBUTE) else {
        return line.to_owned();
    };
    let value = start.saturating_add(ATTRIBUTE.len());
    let Some(length) = line.get(value..).and_then(|rest| rest.find('"')) else {
        return line.to_owned();
    };
    format!(
        "{}{uri}{}",
        line.get(..value).unwrap_or_default(),
        line.get(value.saturating_add(length)..).unwrap_or_default()
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::model::TrackKind;

    fn audio(position: u32, codec: &str, codec_string: &str, bits: u64) -> Track {
        Track {
            kind: TrackKind::Audio,
            position,
            codec: codec.into(),
            codec_string: codec_string.into(),
            language: if position == 0 {
                "jpn".into()
            } else {
                String::new()
            },
            name: String::new(),
            channels: 2,
            width: 0,
            height: 0,
            bits_per_second: bits,
            size_bytes: 1,
        }
    }

    fn video() -> Track {
        Track {
            kind: TrackKind::Video,
            position: 0,
            codec: "av1".into(),
            codec_string: "av01.0.08M.10".into(),
            language: String::new(),
            name: String::new(),
            channels: 0,
            width: 1920,
            height: 1080,
            bits_per_second: 5_000_000,
            size_bytes: 1,
        }
    }

    fn tracks() -> Vec<Track> {
        vec![
            audio(0, "flac", "fLaC", 900_000),
            audio(1, "flac", "fLaC", 1_000_000),
            audio(2, "opus", "Opus", 128_000),
        ]
    }

    #[test]
    fn another_codec_is_listed_alone() {
        let text = master(&video(), &tracks(), 2).unwrap();
        assert_eq!(
            text,
            "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n\
             #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"2\",DEFAULT=YES,AUTOSELECT=YES,CHANNELS=\"2\",URI=\"tracks/audio-2.m3u8\"\n\
             #EXT-X-STREAM-INF:BANDWIDTH=5128000,RESOLUTION=1920x1080,CODECS=\"av01.0.08M.10,Opus\",AUDIO=\"audio\"\n\
             tracks/video.m3u8\n"
        );
    }

    #[test]
    fn tracks_of_one_codec_are_listed_with_the_selected_default() {
        let text = master(&video(), &tracks(), 0).unwrap();
        assert_eq!(
            text,
            "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n\
             #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"0\",LANGUAGE=\"jpn\",DEFAULT=YES,AUTOSELECT=YES,CHANNELS=\"2\",URI=\"tracks/audio-0.m3u8\"\n\
             #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"1\",DEFAULT=NO,AUTOSELECT=YES,CHANNELS=\"2\",URI=\"tracks/audio-1.m3u8\"\n\
             #EXT-X-STREAM-INF:BANDWIDTH=6000000,RESOLUTION=1920x1080,CODECS=\"av01.0.08M.10,fLaC\",AUDIO=\"audio\"\n\
             tracks/video.m3u8\n"
        );
        assert_eq!(master(&video(), &tracks(), 3), None);
    }

    #[test]
    fn media_uris_are_signed_and_byte_ranges_kept() {
        let playlist = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:7\n\
                        #EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n\
                        #EXT-X-MAP:URI=\"video.m4s\",BYTERANGE=\"880@0\"\n\
                        #EXTINF:6.715000,\n#EXT-X-BYTERANGE:1203345@880\nvideo.m4s\n\
                        #EXTINF:2.000000,\n#EXT-X-BYTERANGE:400000@1204225\nvideo.m4s\n\
                        #EXT-X-ENDLIST\n";
        let url = "https://signed.test/media/x/video.m4s?X-Amz-Signature=abc";
        assert_eq!(
            signed(playlist, url),
            format!(
                "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:7\n\
                 #EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n\
                 #EXT-X-MAP:URI=\"{url}\",BYTERANGE=\"880@0\"\n\
                 #EXTINF:6.715000,\n#EXT-X-BYTERANGE:1203345@880\n{url}\n\
                 #EXTINF:2.000000,\n#EXT-X-BYTERANGE:400000@1204225\n{url}\n\
                 #EXT-X-ENDLIST\n"
            )
        );
    }
}
