use std::borrow::Cow;
use thiserror::Error;

/// Order of the channels of a pixel in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelOrder {
    /// As Chromium paints.
    Bgra,
    /// As image files are decoded.
    Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha {
    /// Colours are already multiplied by alpha, as Chromium paints.
    Premultiplied,
    /// Colours are independent of alpha, as image files are decoded.
    Straight,
    /// The fourth byte means nothing.
    Ignored,
}

/// A rectangle in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A picture in memory, four bytes per pixel.
#[derive(Clone, Copy, Debug)]
pub struct Pixels<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    /// Bytes from one row to the next, at least four per pixel.
    pub stride: u32,
    pub order: ChannelOrder,
    pub alpha: Alpha,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum PictureError {
    #[error("a picture of {0} by {1} pixels cannot be shown")]
    Size(u32, u32),
    #[error("the picture holds {actual} bytes instead of {expected}")]
    Truncated { expected: usize, actual: usize },
}

impl<'a> Pixels<'a> {
    /// A picture as Chromium paints it, rows touching.
    pub fn from_page(data: &'a [u8], width: u32, height: u32) -> Self {
        Self {
            data,
            width,
            height,
            stride: width.saturating_mul(4),
            order: ChannelOrder::Bgra,
            alpha: Alpha::Premultiplied,
        }
    }

    /// A picture as image files are decoded, rows touching.
    pub fn from_image(data: &'a [u8], width: u32, height: u32) -> Self {
        Self {
            order: ChannelOrder::Rgba,
            alpha: Alpha::Straight,
            ..Self::from_page(data, width, height)
        }
    }

    pub(super) fn whole(&self) -> PixelRect {
        PixelRect {
            x: 0,
            y: 0,
            width: self.width,
            height: self.height,
        }
    }

    pub(super) fn check(&self, largest: u32) -> Result<(), PictureError> {
        let sides = [self.width, self.height];
        if sides.contains(&0) || sides.iter().any(|side| *side > largest) {
            return Err(PictureError::Size(self.width, self.height));
        }
        let row = self.width as usize * 4;
        let stride = self.stride as usize;
        // The last row may stop right after its last pixel.
        let expected = stride.max(row) * (self.height as usize - 1) + row;
        if stride < row || self.data.len() < expected {
            return Err(PictureError::Truncated {
                expected,
                actual: self.data.len(),
            });
        }
        Ok(())
    }

    /// The rows of `area`, premultiplied, with the distance between two of them in bytes.
    pub(super) fn rows(&self, area: PixelRect) -> (Cow<'a, [u8]>, u32) {
        let first = area.y as usize * self.stride as usize + area.x as usize * 4;
        if self.alpha == Alpha::Premultiplied {
            return (Cow::Borrowed(&self.data[first..]), self.stride);
        }
        let row = area.width as usize * 4;
        let mut copy = Vec::with_capacity(row * area.height as usize);
        for line in self.data[first..]
            .chunks(self.stride as usize)
            .take(area.height as usize)
        {
            copy.extend_from_slice(&line[..row]);
        }
        for pixel in copy.as_chunks_mut::<4>().0 {
            if self.alpha == Alpha::Ignored {
                pixel[3] = u8::MAX;
            } else {
                let alpha = u16::from(pixel[3]);
                for channel in &mut pixel[..3] {
                    *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
                }
            }
        }
        (Cow::Owned(copy), area.width * 4)
    }
}

impl PixelRect {
    /// The part inside a picture, or `None` if there is none.
    pub(super) fn inside(&self, width: u32, height: u32) -> Option<Self> {
        let right = self.x.saturating_add(self.width).min(width);
        let bottom = self.y.saturating_add(self.height).min(height);
        (self.x < right && self.y < bottom).then(|| Self {
            x: self.x,
            y: self.y,
            width: right - self.x,
            height: bottom - self.y,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_pixels_are_multiplied_by_their_alpha() {
        let pixels = Pixels::from_image(&[200, 100, 50, 128], 1, 1);
        assert_eq!(pixels.rows(pixels.whole()).0.as_ref(), [100, 50, 25, 128]);
    }

    #[test]
    fn a_page_is_uploaded_without_a_copy() {
        let data = [1; 16];
        let pixels = Pixels::from_page(&data, 2, 2);
        assert!(matches!(pixels.rows(pixels.whole()).0, Cow::Borrowed(_)));
    }

    #[test]
    fn a_damaged_area_starts_at_its_first_pixel() {
        let data: Vec<u8> = (0..36).collect();
        let pixels = Pixels::from_page(&data, 3, 3);
        let area = PixelRect {
            x: 1,
            y: 2,
            width: 1,
            height: 1,
        };
        assert_eq!(pixels.rows(area).0[..4], [28, 29, 30, 31]);
    }

    #[test]
    fn a_picture_shorter_than_announced_is_refused() {
        let pixels = Pixels::from_page(&[0; 12], 2, 2);
        let refusal = PictureError::Truncated {
            expected: 16,
            actual: 12,
        };
        assert_eq!(pixels.check(64), Err(refusal));
    }

    #[test]
    fn empty_and_oversized_pictures_are_refused() {
        let empty = Pixels::from_page(&[], 0, 4);
        assert_eq!(empty.check(64), Err(PictureError::Size(0, 4)));
        let wide = Pixels::from_page(&[], 65, 1);
        assert_eq!(wide.check(64), Err(PictureError::Size(65, 1)));
    }

    #[test]
    fn damage_outside_the_picture_is_ignored() {
        let damage = PixelRect {
            x: 8,
            y: 8,
            width: 10,
            height: 10,
        };
        assert_eq!(damage.inside(8, 20), None);
        assert_eq!(damage.inside(10, 9).map(|area| area.width), Some(2));
    }
}
