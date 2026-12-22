//! From places in a text to positions on screen, and back.

use super::{Line, Paragraph};
use crate::field::previous_grapheme;
use crate::geometry::Point;
use crate::scene::Rect;
use crate::style::TextAlign;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// A text laid out in a box of a certain width. Positions are relative to the box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CaretMap<'a> {
    pub paragraph: &'a Paragraph,
    pub text: &'a str,
    pub width: f32,
    pub align: TextAlign,
}

impl CaretMap<'_> {
    /// The caret at a place in the text: a rectangle without width, as high as the line.
    pub(crate) fn caret(&self, at: usize) -> Rect {
        let Some(line) = self.paragraph.lines.get(self.line_of(at)) else {
            return Rect::default();
        };
        let stops = self.stops(line);
        let stop = stops.iter().rev().find(|(place, _)| *place <= at);
        let x = stop.or(stops.first()).map_or(0.0, |(_, x)| *x);
        Rect::new(self.left(line) + x, line.top, 0.0, line.height)
    }

    /// The closest place to a position.
    pub(crate) fn place_at(&self, position: Point) -> usize {
        let lines = self.paragraph.lines.iter();
        let above = lines
            .filter(|line| line.top + line.height <= position.y)
            .count();
        self.place_on_line(above, position.x)
    }

    /// The closest place to `x` on a line, or on the last one.
    pub(crate) fn place_on_line(&self, line: usize, x: f32) -> usize {
        let last = self.paragraph.lines.len().saturating_sub(1);
        let Some(line) = self.paragraph.lines.get(line.min(last)) else {
            return 0;
        };
        let x = x - self.left(line);
        let end = self.end_of(line);
        let stops = self
            .stops(line)
            .into_iter()
            .filter(|(place, _)| *place <= end);
        let closest = stops.min_by(|(_, a), (_, b)| (a - x).abs().total_cmp(&(b - x).abs()));
        closest.map_or(end, |(place, _)| place)
    }

    /// The line that holds the caret. A place between two lines belongs to the second.
    pub(crate) fn line_of(&self, at: usize) -> usize {
        let lines = self.paragraph.lines.iter();
        lines
            .filter(|line| line.bytes.start <= at)
            .count()
            .saturating_sub(1)
    }

    pub(crate) fn line_edge(&self, at: usize, end: bool) -> usize {
        match self.paragraph.lines.get(self.line_of(at)) {
            Some(line) if end => self.end_of(line),
            Some(line) => line.bytes.start,
            None => 0,
        }
    }

    pub(crate) fn is_right_to_left(&self, at: usize) -> bool {
        let line = self.paragraph.lines.get(self.line_of(at));
        line.is_some_and(|line| line.rtl)
    }

    /// The rectangles behind a selected range. A selected line break shows as a sliver.
    pub(crate) fn cover(&self, range: &Range<usize>) -> Vec<Rect> {
        const BREAK: f32 = 4.0;
        let mut rects: Vec<Rect> = Vec::new();
        for line in &self.paragraph.lines {
            let left = self.left(line);
            let covered = line.cover(range);
            let words = !covered.is_empty();
            rects.extend(covered.into_iter().map(|rect| Rect {
                x: rect.x + left,
                ..rect
            }));
            let line_break = line.bytes.end;
            if (range.start..range.end).contains(&line_break) && range.start <= line_break {
                let x = if line.rtl {
                    left - BREAK
                } else {
                    left + line.width
                };
                // One shape with the words before it, if they are selected too.
                match rects.last_mut() {
                    Some(last) if words && !line.rtl && (last.right() - x).abs() < 0.5 => {
                        last.width += BREAK;
                    }
                    _ => rects.push(Rect::new(x, line.top, BREAK, line.height)),
                }
            }
        }
        rects
    }

    /// The last place of the line. Where a long paragraph was broken, the place after the last
    /// space is on the next line.
    fn end_of(&self, line: &Line) -> usize {
        if line.continues && !line.bytes.is_empty() {
            previous_grapheme(self.text, line.bytes.end).max(line.bytes.start)
        } else {
            line.bytes.end
        }
    }

    fn left(&self, line: &Line) -> f32 {
        line.indent(self.width, self.align)
    }

    /// Everywhere the caret may stop on the line, in the order of the text.
    fn stops(&self, line: &Line) -> Vec<(usize, f32)> {
        let mut stops = Vec::new();
        let mut last: Option<(usize, f32)> = None;
        let same = |a: &cosmic_text::LayoutGlyph, b: &cosmic_text::LayoutGlyph| a.start == b.start;
        for glyphs in line.glyphs.chunk_by(same) {
            let left = glyphs.iter().map(|glyph| glyph.x).fold(f32::MAX, f32::min);
            let right = glyphs
                .iter()
                .map(|glyph| glyph.x + glyph.w)
                .fold(f32::MIN, f32::max);
            let backwards = glyphs[0].level.is_rtl();
            let bytes = line.glyph_range(&glyphs[0]);
            let letters = self.text.get(bytes.clone()).unwrap_or_default();
            // A ligature is shared between its letters.
            let count = letters.graphemes(true).count().max(1) as f32;
            for (rank, (offset, _)) in letters.grapheme_indices(true).enumerate() {
                let share = (right - left) * rank as f32 / count;
                let x = if backwards {
                    right - share
                } else {
                    left + share
                };
                stops.push((bytes.start + offset, x));
            }
            if last.is_none_or(|(end, _)| end < bytes.end) {
                last = Some((bytes.end, if backwards { left } else { right }));
            }
        }
        let edge = if line.rtl { 0.0 } else { line.width };
        // The space where a line was broken has no glyph: the caret stops before it too.
        let last = last.unwrap_or((line.bytes.end, edge));
        stops.push(last);
        stops.push((line.bytes.end, last.1));
        stops.sort_by_key(|(place, _)| *place);
        stops.dedup_by_key(|(place, _)| *place);
        stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{LineMode, Type};
    use crate::text::{Fonts, Request};
    use proptest::prelude::*;
    use std::sync::Arc;

    fn lay_out(text: &str, width: f32) -> Arc<Paragraph> {
        let style = Type {
            lines: LineMode::Wrap,
            ..Type::default()
        };
        Fonts::embedded()
            .lock()
            .fit(&Request::new(text, &style, &[]), width)
    }

    fn map<'a>(paragraph: &'a Paragraph, text: &'a str) -> CaretMap<'a> {
        CaretMap {
            paragraph,
            text,
            width: 200.0,
            align: TextAlign::Start,
        }
    }

    #[test]
    fn the_caret_goes_from_one_side_of_the_text_to_the_other() {
        let text = "Hello";
        let paragraph = lay_out(text, 200.0);
        let map = map(&paragraph, text);
        assert!(map.caret(0).x.abs() < 0.01);
        assert!((map.caret(5).x - paragraph.width).abs() < 0.01);
        assert!(map.caret(2).x > map.caret(1).x);
    }

    #[test]
    fn an_empty_line_has_a_place_for_the_caret() {
        let text = "a\n\nb\n";
        let paragraph = lay_out(text, 200.0);
        assert_eq!(paragraph.lines.len(), 4);
        let map = map(&paragraph, text);
        let lines = [0, 2, 3, 5].map(|at| map.line_of(at));
        assert_eq!(lines, [0, 1, 2, 3]);
        assert_eq!(map.place_at(Point::new(50.0, map.caret(2).y + 1.0)), 2);
    }

    #[test]
    fn the_end_of_a_broken_line_stays_on_it() {
        let text = "one two three four five six seven";
        let paragraph = lay_out(text, 80.0);
        assert!(paragraph.lines.len() > 1);
        let map = map(&paragraph, text);
        let end = map.line_edge(0, true);
        assert_eq!(map.line_of(end), 0);
        assert_eq!(map.place_at(Point::new(1000.0, 1.0)), end);
        assert_eq!(
            map.line_edge(paragraph.lines[1].bytes.start, false),
            end + 1
        );
    }

    #[test]
    fn right_to_left_text_starts_on_the_right() {
        let text = "שלום";
        let paragraph = lay_out(text, 200.0);
        let map = map(&paragraph, text);
        assert!(map.is_right_to_left(0));
        assert!((map.caret(0).x - 200.0).abs() < 0.01);
        assert!(map.caret(text.len()).x < map.caret(0).x);
    }

    #[test]
    fn a_selected_line_break_can_be_seen() {
        let text = "a\n\nb";
        let paragraph = lay_out(text, 200.0);
        let map = map(&paragraph, text);
        assert_eq!(map.cover(&(1..3)).len(), 2);
        assert_eq!(map.cover(&(0..1)).len(), 1);
        let (letter, line) = (map.cover(&(0..1)), map.cover(&(0..2)));
        assert_eq!(line.len(), 1, "one shape with the words");
        assert!(line[0].width > letter[0].width);
    }

    proptest! {
        #[test]
        fn pointing_at_the_caret_finds_its_place(
            text in "[a-z ]{1,60}", at in 0_usize..60, width in 60.0_f32..300.0,
        ) {
            let paragraph = lay_out(&text, width);
            let map = CaretMap { paragraph: &paragraph, text: &text, width, align: TextAlign::Center };
            let at = at.min(text.len());
            let caret = map.caret(at);
            let middle = Point::new(caret.x, caret.y + caret.height / 2.0);
            let found = map.caret(map.place_at(middle));
            prop_assert!((found.x - caret.x).abs() < 0.1 && (found.y - caret.y).abs() < 0.1);
        }
    }
}
