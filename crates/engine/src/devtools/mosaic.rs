use image::{ImageError, ImageFormat, RgbImage, imageops};
use std::io::Cursor;

/// Puts pictures of equal width under one another.
pub(super) fn stitch(tiles: &[Vec<u8>]) -> Result<Vec<u8>, ImageError> {
    let mut pictures = Vec::with_capacity(tiles.len());
    for tile in tiles {
        pictures.push(image::load_from_memory_with_format(tile, ImageFormat::Png)?.into_rgb8());
    }
    let width = pictures.iter().map(RgbImage::width).min().unwrap_or(0);
    let height = pictures.iter().map(RgbImage::height).sum();
    let mut whole = RgbImage::new(width, height);
    let mut y = 0;
    for picture in &pictures {
        imageops::replace(&mut whole, picture, 0, y);
        y += i64::from(picture.height());
    }
    let mut png = Vec::new();
    whole.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn tile(height: u32, color: [u8; 3]) -> Vec<u8> {
        let mut png = Vec::new();
        RgbImage::from_pixel(4, height, Rgb(color))
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        png
    }

    #[test]
    fn tiles_follow_one_another_from_top_to_bottom() {
        let whole = stitch(&[tile(3, [255, 0, 0]), tile(2, [0, 0, 255])]).unwrap();
        let whole = image::load_from_memory(&whole).unwrap().into_rgb8();
        assert_eq!(whole.dimensions(), (4, 5));
        assert_eq!(whole.get_pixel(0, 2).0, [255, 0, 0]);
        assert_eq!(whole.get_pixel(3, 3).0, [0, 0, 255]);
    }

    #[test]
    fn a_damaged_tile_is_an_error() {
        assert!(stitch(&[b"not a picture".to_vec()]).is_err());
    }
}
