//! Several sizes of a picture in one file.

use super::Icon;
use crate::failure::{Failure, Result};
use image::ExtendedColorType;
use image::codecs::ico::{IcoEncoder, IcoFrame};

const SIDES: [u32; 6] = [16, 24, 32, 48, 64, 256];

pub(super) fn encode(icon: &Icon) -> Result<Vec<u8>> {
    let failed = |error: image::ImageError| Failure::Drawing(error.to_string());
    let frames = SIDES
        .into_iter()
        .map(|side| {
            let pixels = icon.pixels(side)?.concat();
            IcoFrame::as_png(&pixels, side, side, ExtendedColorType::Rgba8).map_err(failed)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut file = Vec::new();
    IcoEncoder::new(&mut file)
        .encode_images(&frames)
        .map_err(failed)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_holds_every_size_and_readers_take_the_largest() {
        let file = encode(&Icon::of_the_brand().unwrap()).unwrap();
        assert_eq!(usize::from(file[4]), SIDES.len());
        let picture = image::load_from_memory(&file).unwrap();
        assert_eq!(picture.width(), 256);
    }
}
