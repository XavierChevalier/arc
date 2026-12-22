use crate::scene::Rect;
use crate::style::TextAlign;
use cosmic_text::LayoutGlyph;
use std::ops::Range;

/// A shaped and wrapped text, in logical pixels from its top left corner. Lines start at zero:
/// alignment is decided when painting.
#[derive(Clone, Debug, Default)]
pub(crate) struct Paragraph {
    pub lines: Vec<Line>,
    /// Width of the longest line.
    pub width: f32,
    pub height: f32,
    /// Width under which the text cannot go without breaking words.
    pub min_width: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub glyphs: Vec<LayoutGlyph>,
    /// Where the paragraph of origin starts in the whole text: glyphs count from there.
    pub text_offset: usize,
    /// The part of the whole text on this line, without the line break.
    pub bytes: Range<usize>,
    /// The paragraph goes on with the next line.
    pub continues: bool,
    pub top: f32,
    pub height: f32,
    pub baseline: f32,
    pub width: f32,
    /// Written from right to left.
    pub rtl: bool,
}

impl Line {
    /// The empty space on the left of the line in a box of this width.
    pub(crate) fn indent(&self, width: f32, align: TextAlign) -> f32 {
        let free = width - self.width;
        match (align, self.rtl) {
            (TextAlign::Center, _) => free / 2.0,
            (TextAlign::Start, false) | (TextAlign::End, true) => 0.0,
            (TextAlign::End, false) | (TextAlign::Start, true) => free,
        }
    }

    /// Bytes of the whole text a glyph stands for.
    pub(crate) fn glyph_range(&self, glyph: &LayoutGlyph) -> Range<usize> {
        self.text_offset + glyph.start..self.text_offset + glyph.end
    }

    /// The rectangles covering `range`, several of them when directions are mixed.
    pub(crate) fn cover(&self, range: &Range<usize>) -> Vec<Rect> {
        let mut rects: Vec<Rect> = Vec::new();
        for glyph in &self.glyphs {
            let bytes = self.glyph_range(glyph);
            if bytes.end <= range.start || bytes.start >= range.end {
                continue;
            }
            match rects.last_mut() {
                Some(last) if (last.right() - glyph.x).abs() < 0.5 => last.width += glyph.w,
                _ => rects.push(Rect::new(glyph.x, self.top, glyph.w, self.height)),
            }
        }
        rects
    }
}
