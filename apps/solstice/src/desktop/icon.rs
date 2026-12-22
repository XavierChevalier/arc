//! The icon of the windows, for the systems that do not take it from the installed application.

use crate::pictures::decode;
use image::{ImageFormat, RgbaImage};
use std::io::Cursor;

const DRAWING: &[u8] = include_bytes!("../../../../assets/brand/app-icon.svg");
const SIDE: u32 = 128;

/// A PNG file.
pub(crate) fn icon() -> Option<Vec<u8>> {
    let mut bitmap = decode(DRAWING, SIDE).ok()?;
    for pixel in bitmap.data.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            let straight = u16::from(*channel) * 255 / alpha.max(1);
            *channel = straight.min(255) as u8;
        }
    }
    let picture = RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.data)?;
    let mut png = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_a_square_picture_with_colours() {
        let icon = image::load_from_memory(&icon().unwrap())
            .unwrap()
            .into_rgba8();
        assert_eq!(icon.dimensions(), (SIDE, SIDE));
        let center = icon.get_pixel(SIDE / 2, SIDE / 2);
        assert_eq!(center.0[3], 255);
    }
}
