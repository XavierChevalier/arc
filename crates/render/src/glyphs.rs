//! How the renderer gets the shape of a glyph.
//!
//! The toolkit shapes text and owns the fonts. The renderer only knows cache keys, and asks for
//! the bitmap of a key the first time it meets it. The fonts are lent for the time of a frame,
//! which spares any shared ownership between the two.

use cosmic_text::{CacheKey, FontSystem, SwashCache, SwashContent};
use std::fmt;
use swash::scale::Source;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphContent {
    /// One byte of coverage per pixel, tinted with the colour of the text.
    Mask,
    /// Premultiplied RGBA, drawn as it is.
    Color,
}

/// A rasterised glyph. `left` and `top` go from the pen to the top left pixel, `top` upwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphImage {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub content: GlyphContent,
    pub data: Vec<u8>,
}

/// Rasterises glyphs. Called once per key as long as the glyph stays in use.
pub trait GlyphSource {
    /// `None` when the glyph has no visible shape or is unknown.
    fn rasterise(&mut self, key: CacheKey) -> Option<GlyphImage>;
}

/// The fonts that shaped the text, lent to the renderer with the scaler that draws them.
pub struct FontGlyphs<'a> {
    pub fonts: &'a mut FontSystem,
    pub scaler: &'a mut SwashCache,
}

impl fmt::Debug for FontGlyphs<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("FontGlyphs").finish_non_exhaustive()
    }
}

impl GlyphSource for FontGlyphs<'_> {
    fn rasterise(&mut self, key: CacheKey) -> Option<GlyphImage> {
        // The atlas is the cache: a second copy in memory would never be read.
        let image = self.scaler.get_image_uncached(self.fonts, key)?;
        let (content, data) = match image.content {
            SwashContent::Mask => (GlyphContent::Mask, image.data),
            SwashContent::SubpixelMask => (GlyphContent::Mask, gray(&image.data)),
            SwashContent::Color => (GlyphContent::Color, blended(image.data, image.source)),
        };
        Some(GlyphImage {
            left: image.placement.left,
            top: image.placement.top,
            width: image.placement.width,
            height: image.placement.height,
            content,
            data,
        })
    }
}

/// For scenes without text.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoGlyphs;

impl GlyphSource for NoGlyphs {
    fn rasterise(&mut self, _: CacheKey) -> Option<GlyphImage> {
        None
    }
}

/// Averages the three coverages of a pixel meant for coloured stripes.
fn gray(stripes: &[u8]) -> Vec<u8> {
    stripes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            (pixel[..3]
                .iter()
                .map(|&share| u16::from(share))
                .sum::<u16>()
                / 3) as u8
        })
        .collect()
}

/// Premultiplied pixels, whatever the kind of colour font. Bitmaps come with their alpha apart;
/// painted outlines were stacked over nothing, which has already multiplied them.
fn blended(mut data: Vec<u8>, source: Source) -> Vec<u8> {
    if matches!(source, Source::ColorBitmap(_)) {
        for pixel in data.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    use swash::scale::StrikeWith;

    #[test]
    fn striped_coverage_becomes_gray() {
        assert_eq!(gray(&[0, 90, 180, 0, 255, 255, 255, 255]), [90, 255]);
    }

    #[test]
    fn emoji_bitmaps_are_multiplied_by_their_alpha() {
        let pixels = vec![200, 10, 128, 128, 255, 90, 0, 255, 255, 255, 255, 0];
        assert_eq!(
            blended(pixels, Source::ColorBitmap(StrikeWith::BestFit)),
            [100, 5, 64, 128, 255, 90, 0, 255, 0, 0, 0, 0]
        );
    }

    #[test]
    fn painted_outlines_are_left_alone() {
        let pixels = vec![100, 5, 64, 128];
        assert_eq!(blended(pixels.clone(), Source::ColorOutline(0)), pixels);
    }
}
