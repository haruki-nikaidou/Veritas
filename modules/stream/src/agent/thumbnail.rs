//! The ffmpeg command line that takes one frame of a video as its
//! thumbnail, and whether a frame is worth showing.

use super::probe::Container;
use std::ffi::OsString;
use std::path::Path;

/// Where in the video a frame is looked for, in percent of its length: the
/// first that is not blank is taken.
pub const POSITIONS: [u64; 10] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 5];

/// The brightest a pixel of a black frame is, and the darkest one of a white
/// frame, of 0 to 255.
const DARK: u8 = 32;
const BRIGHT: u8 = 224;
/// How many percent of a blank frame's pixels are dark, or bright: the rest
/// may be a line of credits.
const BLANK_PERCENT: usize = 95;

/// ffmpeg's arguments to write the frame `at_ms` into `source`'s stream
/// `video_index` to `image`, a JPEG 640 pixels wide, and its brightness to
/// the standard output: one byte per pixel of the frame scaled to 64 by 36.
pub fn arguments(
    container: Container,
    source: &Path,
    video_index: u32,
    at_ms: u64,
    image: &Path,
) -> Vec<OsString> {
    let at = format!("{at_ms}ms");
    // A JPEG is BT.601 at full range, and has square pixels.
    let graph = format!(
        "[0:{video_index}]split[image][small];\
         [image]scale=640:640/dar:out_color_matrix=bt601:out_range=full,setsar=1,format=yuvj420p[image];\
         [small]scale=64:36:flags=area:out_range=full,format=gray[small]"
    );
    let mut arguments: Vec<OsString> = [
        "-nostdin",
        "-hide_banner",
        "-v",
        "error",
        "-y",
        "-ss",
        at.as_str(),
        "-f",
        container.demuxer(),
        "-i",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    arguments.push(source.as_os_str().to_owned());
    arguments.extend(
        [
            "-filter_complex",
            graph.as_str(),
            "-map",
            "[image]",
            "-frames:v",
            "1",
            "-c:v",
            "mjpeg",
            "-q:v",
            "4",
            "-f",
            "image2",
            "-update",
            "1",
        ]
        .into_iter()
        .map(OsString::from),
    );
    arguments.push(image.as_os_str().to_owned());
    arguments.extend(
        [
            "-map",
            "[small]",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ]
        .into_iter()
        .map(OsString::from),
    );
    arguments
}

/// Whether a frame is black or white all over, or almost, by the brightness
/// of its pixels. No pixels are blank too: there was no frame.
pub fn is_blank(brightness: &[u8]) -> bool {
    let dark = brightness.iter().filter(|&&pixel| pixel <= DARK).count();
    let bright = brightness.iter().filter(|&&pixel| pixel >= BRIGHT).count();
    dark.max(bright).saturating_mul(100) >= brightness.len().saturating_mul(BLANK_PERCENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_almost_black_or_white_frame_is_blank() {
        let frame = |pixels: &[(u8, usize)]| -> Vec<u8> {
            pixels
                .iter()
                .flat_map(|&(value, count)| std::iter::repeat_n(value, count))
                .collect()
        };
        assert!(is_blank(&[]));
        assert!(is_blank(&frame(&[(0, 100)])));
        assert!(is_blank(&frame(&[(255, 100)])));
        assert!(is_blank(&frame(&[(20, 96), (200, 4)])));
        assert!(is_blank(&frame(&[(240, 95), (10, 5)])));
        assert!(!is_blank(&frame(&[(0, 90), (120, 10)])));
        // A grey frame, and one half black and half white, show something.
        assert!(!is_blank(&frame(&[(128, 100)])));
        assert!(!is_blank(&frame(&[(0, 50), (255, 50)])));
    }
}
