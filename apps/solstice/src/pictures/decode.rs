//! Turning files into pixels. Icons come from any site: nothing in them can be trusted, neither
//! their format, nor their size, nor the work they ask for.

use super::drawing;
use image::imageops::{self, FilterType};
use image::{ImageReader, Limits, RgbaImage};
use solstice_render::{Alpha, ChannelOrder, Pixels};
use std::fmt;
use std::io::Cursor;
use thiserror::Error;

/// Memory a file may ask for while it is decoded: a picture of 4096 by 4096 pixels.
const DECODING_BYTES: u64 = 64 * 1024 * 1024;
/// Larger ones are not icons, and no board needs them.
const LONGEST_SIDE: u32 = 16_384;

/// Premultiplied RGBA, rows touching.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Bitmap {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) data: Vec<u8>,
}

impl fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bitmap({} x {})", self.width, self.height)
    }
}

impl Bitmap {
    pub(crate) fn pixels(&self) -> Pixels<'_> {
        Pixels {
            data: &self.data,
            width: self.width,
            height: self.height,
            stride: self.width * 4,
            order: ChannelOrder::Rgba,
            alpha: Alpha::Premultiplied,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub(crate) enum DecodeError {
    #[error("this is not a picture, or not of a known kind")]
    Unknown,
    #[error("the picture is empty")]
    Empty,
    #[error("the picture asks for too much work")]
    TooMuch,
    #[error("the picture is damaged: {0}")]
    Damaged(String),
}

/// Reads a picture, made smaller if one of its sides is longer than `longest`.
pub(crate) fn decode(bytes: &[u8], longest: u32) -> Result<Bitmap, DecodeError> {
    if let Some(text) = drawing::recognise(bytes) {
        return drawing::draw(text, longest);
    }
    let mut picture = reader(bytes)?
        .decode()
        .map_err(|error| failure(&error))?
        .into_rgba8();
    if picture.width() == 0 || picture.height() == 0 {
        return Err(DecodeError::Empty);
    }
    // Before scaling: the colour of invisible pixels must not leak into visible ones.
    premultiply(&mut picture);
    let (width, height) = reduced(picture.dimensions(), longest);
    if (width, height) != picture.dimensions() {
        picture = imageops::resize(&picture, width, height, FilterType::Triangle);
    }
    Ok(Bitmap {
        width,
        height,
        data: picture.into_raw(),
    })
}

/// The size of a picture in pixels, without reading all of it.
pub(crate) fn measure(bytes: &[u8]) -> Result<(u32, u32), DecodeError> {
    reader(bytes)?
        .into_dimensions()
        .map_err(|error| failure(&error))
        .and_then(|(width, height)| match (width, height) {
            (0, _) | (_, 0) => Err(DecodeError::Empty),
            size => Ok(size),
        })
}

fn reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, DecodeError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| DecodeError::Damaged(error.to_string()))?;
    if reader.format().is_none() {
        return Err(DecodeError::Unknown);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(LONGEST_SIDE);
    limits.max_image_height = Some(LONGEST_SIDE);
    limits.max_alloc = Some(DECODING_BYTES);
    reader.limits(limits);
    Ok(reader)
}

fn failure(error: &image::ImageError) -> DecodeError {
    match error {
        image::ImageError::Limits(_) => DecodeError::TooMuch,
        image::ImageError::Unsupported(_) => DecodeError::Unknown,
        other => DecodeError::Damaged(other.to_string()),
    }
}

/// Keeps the proportions; no side vanishes.
fn reduced((width, height): (u32, u32), longest: u32) -> (u32, u32) {
    let side = width.max(height);
    if side <= longest {
        return (width, height);
    }
    let scaled = |length: u32| {
        let scaled = u64::from(length) * u64::from(longest) / u64::from(side);
        (scaled as u32).max(1)
    };
    (scaled(width), scaled(height))
}

fn premultiply(picture: &mut RgbaImage) {
    for pixel in picture.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let times = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        pixel.0 = [times(red), times(green), times(blue), alpha];
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    pub(crate) fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let picture = RgbaImage::from_pixel(width, height, Rgba(color));
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::testing::png;
    use super::*;
    use image::{ImageFormat, Rgba};
    use proptest::prelude::*;

    #[test]
    fn a_small_picture_keeps_its_size() {
        let bitmap = decode(&png(3, 2, [255, 0, 0, 255]), 64).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (3, 2));
        assert_eq!(bitmap.data[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn a_large_picture_is_reduced_without_being_stretched() {
        let bitmap = decode(&png(400, 100, [0, 0, 255, 255]), 64).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (64, 16));
        let thread = decode(&png(400, 1, [0, 0, 255, 255]), 64).unwrap();
        assert_eq!((thread.width, thread.height), (64, 1));
    }

    #[test]
    fn the_colour_of_invisible_pixels_does_not_show_when_reduced() {
        let picture = RgbaImage::from_fn(128, 128, |x, _| {
            if x % 2 == 0 {
                Rgba([0, 255, 0, 255])
            } else {
                Rgba([255, 0, 0, 0])
            }
        });
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        let bitmap = decode(&bytes, 64).unwrap();
        assert!(bitmap.data.chunks(4).all(|pixel| pixel[0] == 0));
    }

    #[test]
    fn a_small_file_that_unfolds_into_a_huge_picture_is_refused() {
        // Announces 16000 by 16000 pixels.
        let mut bomb = png(1, 1, [0; 4]);
        bomb[16..24].copy_from_slice(&[0, 0, 62, 128, 0, 0, 62, 128]);
        assert!(decode(&bomb, 64).is_err());
    }

    #[test]
    fn a_text_is_not_a_picture() {
        assert_eq!(decode(b"<!doctype html>404", 64), Err(DecodeError::Unknown));
        assert_eq!(measure(b""), Err(DecodeError::Unknown));
    }

    #[test]
    fn a_picture_is_measured_as_it_is_stored() {
        assert_eq!(measure(&png(300, 200, [0; 4])), Ok((300, 200)));
    }

    proptest! {
        #[test]
        fn damaged_files_are_refused_and_nothing_else(
            position in 0_usize..60,
            value: u8,
            cut in 0_usize..60,
        ) {
            let mut bytes = png(8, 8, [9, 9, 9, 128]);
            let position = position % bytes.len();
            bytes[position] = value;
            bytes.truncate(bytes.len() - cut % bytes.len());
            if let Ok(bitmap) = decode(&bytes, 64) {
                prop_assert_eq!(bitmap.data.len() as u32, bitmap.width * bitmap.height * 4);
                prop_assert!(bitmap.width <= 64 && bitmap.height <= 64);
            }
        }

        #[test]
        fn reducing_never_exceeds_the_limit(width in 1_u32..20_000, height in 1_u32..20_000) {
            let (w, h) = reduced((width, height), 64);
            prop_assert!((1..=64).contains(&w) && (1..=64).contains(&h));
        }
    }
}
