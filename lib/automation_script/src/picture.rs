//! Pictures a script shows with `show`: checked, brought to a size every
//! model takes, and given a title card when asked.

use std::io::Cursor;

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use noto_sans_mono_bitmap::{FontWeight, RasterHeight, get_raster, get_raster_width};

use crate::host::HostError;

/// The largest file read as a picture.
pub(crate) const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// The longest side of a shown picture. Models scale a larger one down
/// themselves, and providers refuse one far larger.
const MAX_SIDE: u32 = 1568;
/// The most pixels of a picture that is decoded: a small file can state a
/// size that would take gigabytes.
const MAX_PIXELS: u64 = 50_000_000;
/// The largest file shown as it is; a larger one is written again.
const MAX_KEPT_BYTES: usize = 512 * 1024;
const JPEG_QUALITY: u8 = 85;

/// The card's black border around its text, in pixels.
const CARD_PADDING: u32 = 6;
/// What a path cut to its end starts with, where there is room for it.
const CUT: &str = "...";
/// The fewest characters a card has for [`CUT`] to be worth its room.
const MIN_CHARS_FOR_CUT: usize = 8;

/// A picture an input showed with `show(name, file)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub name: String,
    /// The file's canonical path.
    pub path: String,
    /// A JPEG, PNG, GIF or WebP file.
    pub body: Bytes,
}

/// The picture file `body` as it is shown, with `card` written on it when
/// there is one. It is always decoded, so a broken file is refused here and
/// not by the model's provider, which would fail the whole model call.
pub(crate) fn prepare(body: Bytes, card: Option<&str>) -> Result<Bytes, HostError> {
    let unreadable =
        |_| HostError::new("the file is no picture that can be shown: JPEG, PNG, GIF or WebP");
    let mut decoder = ImageReader::new(Cursor::new(&body))
        .with_guessed_format()
        .map_err(|_| HostError::new("the file cannot be read"))?
        .into_decoder()
        .map_err(unreadable)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width).saturating_mul(u64::from(height)) > MAX_PIXELS {
        return Err(HostError::new("the picture is over 50 megapixels"));
    }
    let orientation = decoder.orientation().map_err(unreadable)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(unreadable)?;

    let large = width.max(height) > MAX_SIDE;
    let as_it_is = card.is_none()
        && !large
        && orientation == Orientation::NoTransforms
        && body.len() <= MAX_KEPT_BYTES;
    if as_it_is {
        return Ok(body);
    }
    image.apply_orientation(orientation);
    if large {
        image = image.thumbnail(MAX_SIDE, MAX_SIDE);
    }
    let mut picture = opaque(image);
    if let Some(card) = card {
        title_card(&mut picture, card);
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&picture)
        .map_err(|_| HostError::new("the picture cannot be written"))?;
    Ok(Bytes::from(jpeg))
}

/// `image` without transparency: what shows through is white.
fn opaque(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let mut page = RgbaImage::from_pixel(image.width(), image.height(), Rgba([255; 4]));
    imageops::overlay(&mut page, &image.into_rgba8(), 0, 0);
    DynamicImage::from(page).into_rgb8()
}

/// Write `path` in the top left corner of `picture`, white on a black
/// rectangle, as much of its end as fits.
fn title_card(picture: &mut RgbImage, path: &str) {
    let size = match picture.width() {
        0..480 => RasterHeight::Size16,
        480..800 => RasterHeight::Size20,
        800..1280 => RasterHeight::Size24,
        _ => RasterHeight::Size32,
    };
    let advance = u32::try_from(get_raster_width(FontWeight::Regular, size)).unwrap_or(u32::MAX);
    let borders = CARD_PADDING.saturating_mul(2);
    let room = picture
        .width()
        .saturating_sub(borders)
        .checked_div(advance)
        .unwrap_or(0);
    let text = end_of(path, usize::try_from(room).unwrap_or(usize::MAX));
    if text.is_empty() {
        return;
    }

    let glyphs = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    let card_width = glyphs.saturating_mul(advance).saturating_add(borders);
    let line = u32::try_from(size.val()).unwrap_or(u32::MAX);
    let card_height = line.saturating_add(borders).min(picture.height());
    let black = RgbImage::new(card_width, card_height);
    imageops::replace(picture, &black, 0, 0);

    for (left, glyph) in (CARD_PADDING..).step_by(advance as usize).zip(text.chars()) {
        // The font has every character of ASCII, and a path is ASCII.
        let raster = get_raster(glyph, FontWeight::Regular, size)
            .or_else(|| get_raster('?', FontWeight::Regular, size));
        let Some(raster) = raster else { continue };
        for (y, row) in (CARD_PADDING..).zip(raster.rows()) {
            for (x, light) in (left..).zip(row) {
                if let Some(pixel) = picture.get_pixel_mut_checked(x, y) {
                    *pixel = Rgb([*light; 3]);
                }
            }
        }
    }
}

/// `path` when it has at most `room` characters, else its last ones, which
/// name the file.
fn end_of(path: &str, room: usize) -> String {
    let count = path.chars().count();
    if count <= room {
        return path.to_owned();
    }
    let cut = if room >= MIN_CHARS_FOR_CUT { CUT } else { "" };
    let kept = room.saturating_sub(cut.len());
    let end: String = path.chars().skip(count.saturating_sub(kept)).collect();
    format!("{cut}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    /// Neutral, so that a JPEG blurs no colour into what is beside it.
    const GREY: Rgb<u8> = Rgb([128; 3]);

    fn encoded(image: &DynamicImage, format: ImageFormat) -> Bytes {
        let mut body = Cursor::new(Vec::new());
        image.write_to(&mut body, format).unwrap();
        Bytes::from(body.into_inner())
    }

    fn grey(width: u32, height: u32) -> DynamicImage {
        RgbImage::from_pixel(width, height, GREY).into()
    }

    fn decoded(body: &Bytes) -> RgbImage {
        image::load_from_memory(body).unwrap().into_rgb8()
    }

    fn near(pixel: &Rgb<u8>, expected: Rgb<u8>) -> bool {
        pixel
            .0
            .iter()
            .zip(expected.0)
            .all(|(is, wanted)| is.abs_diff(wanted) < 24)
    }

    #[test]
    fn a_picture_that_fits_is_shown_as_it_is() {
        for format in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::Gif,
            ImageFormat::WebP,
        ] {
            let body = encoded(&grey(64, 32), format);
            assert_eq!(prepare(body.clone(), None).unwrap(), body, "{format:?}");
        }
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        let whole = encoded(&grey(64, 32), ImageFormat::Png);
        for body in [
            Bytes::new(),
            Bytes::from_static(b"plain text"),
            whole.slice(..40),
        ] {
            assert!(prepare(body, None).is_err());
        }
        // A PNG header alone, stating 60 000 by 60 000 pixels.
        let mut bomb = whole.to_vec();
        bomb[16..20].copy_from_slice(&60_000_u32.to_be_bytes());
        bomb[20..24].copy_from_slice(&60_000_u32.to_be_bytes());
        assert!(prepare(Bytes::from(bomb), None).is_err());
    }

    #[test]
    fn a_large_picture_is_scaled_down_in_proportion() {
        let body = encoded(&grey(4000, 2000), ImageFormat::Png);
        let shown = decoded(&prepare(body, None).unwrap());
        assert_eq!(shown.dimensions(), (MAX_SIDE, MAX_SIDE / 2));
    }

    #[test]
    fn a_card_is_white_text_on_black_in_the_top_left_corner() {
        let body = encoded(&grey(960, 540), ImageFormat::Png);
        let path = "/session/frames/a.jpg";
        let shown = decoded(&prepare(body, Some(path)).unwrap());
        assert_eq!(shown.dimensions(), (960, 540));
        let advance = get_raster_width(FontWeight::Regular, RasterHeight::Size24) as u32;
        let right = path.len() as u32 * advance + 2 * CARD_PADDING;
        let bottom = 24 + 2 * CARD_PADDING;
        assert!(near(shown.get_pixel(0, 0), Rgb([0; 3])));
        assert!(near(shown.get_pixel(right - 3, bottom - 3), Rgb([0; 3])));
        let lit = (0..right)
            .flat_map(|x| (0..bottom).map(move |y| (x, y)))
            .filter(|(x, y)| near(shown.get_pixel(*x, *y), Rgb([255; 3])))
            .count();
        assert!(lit > 100, "{lit}");
        // The rest of the picture is left alone.
        for (x, y) in [(right + 16, 4), (4, bottom + 16), (900, 500)] {
            assert!(near(shown.get_pixel(x, y), GREY), "{x} {y}");
        }
    }

    #[test]
    fn a_card_stays_inside_any_picture() {
        let path = "/session/disc/BDMV/STREAM/00003.jpg".repeat(20);
        for (width, height) in [(1, 1), (15, 5), (64, 8), (200, 200), (1568, 20)] {
            let body = encoded(&grey(width, height), ImageFormat::Png);
            let shown = decoded(&prepare(body, Some(&path)).unwrap());
            assert_eq!(shown.dimensions(), (width, height));
        }
    }

    #[test]
    fn a_path_too_long_keeps_its_last_characters() {
        let path = "/session/frames/clip-05m.jpg";
        assert_eq!(end_of(path, path.len()), path);
        assert_eq!(end_of(path, 14), "...lip-05m.jpg");
        assert_eq!(end_of(path, 4), ".jpg");
        assert_eq!(end_of(path, 0), "");
    }

    #[test]
    fn transparency_becomes_white() {
        let clear = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 0]));
        assert_eq!(opaque(clear.into()).get_pixel(5, 5), &Rgb([255; 3]));
    }
}
