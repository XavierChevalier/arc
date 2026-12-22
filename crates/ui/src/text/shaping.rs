//! The bridge to `cosmic-text`: a request in, a [`Paragraph`] out.

use super::cache::Request;
use super::fonts::{MONO_FAMILY, SANS_FAMILY};
use super::{Line, Paragraph};
use crate::style::{Family, LineMode};
use cosmic_text::{
    Attrs, Buffer, BufferLine, Ellipsize, EllipsizeHeightLimit, FontSystem, LayoutGlyph, LayoutRun,
    Metrics, Shaping, Weight, Wrap,
};
use std::borrow::Cow;
use std::ops::Range;

/// Finds the glyphs of a text. Breaking it into lines is a separate, much cheaper step.
pub(super) fn shape(request: &Request<'_>) -> Buffer {
    let metrics = Metrics::new(request.size.max(1.0), request.line_height.max(1.0));
    let mut buffer = Buffer::new_empty(metrics);
    let base = attributes(request.family, request.weight);
    let hidden = hidden_part(request);
    let text = without_separators(request, &hidden);
    // Too long to be read: a heavier part would not be missed.
    if request.bold.is_empty() || !hidden.is_empty() {
        buffer.set_text(&text, &base, Shaping::Advanced, None);
    } else {
        let spans = spans(&text, request);
        buffer.set_rich_text(spans, &base, Shaping::Advanced, None);
    }
    buffer
}

/// Breaks a shaped text at `width`; `None` keeps each paragraph on one line.
pub(super) fn break_lines(
    system: &mut FontSystem,
    buffer: &mut Buffer,
    request: &Request<'_>,
    width: Option<f32>,
) -> Paragraph {
    let (wrap, ellipsize) = line_breaking(request.lines, width);
    buffer.set_wrap(wrap);
    buffer.set_ellipsize(ellipsize);
    buffer.set_size(width, None);
    buffer.shape_until_scroll(system, false);
    collect(buffer, request)
}

/// More bytes than any screen shows on one line.
const LONGEST_LINE: usize = 4096;

/// The part of a shortened text that is out of sight at any width. A page can write an address of
/// millions of letters: finding all their glyphs would take seconds, during which nothing moves.
fn hidden_part(request: &Request<'_>) -> Range<usize> {
    let text = request.text;
    let (from, to) = match request.lines {
        LineMode::Wrap | LineMode::Single => return 0..0,
        LineMode::Clamp(lines) => (LONGEST_LINE * usize::from(lines), text.len()),
        LineMode::Middle => (
            LONGEST_LINE / 2,
            text.len().saturating_sub(LONGEST_LINE / 2),
        ),
        LineMode::Start => (0, text.len().saturating_sub(LONGEST_LINE)),
    };
    if from >= to {
        return 0..0;
    }
    text.floor_char_boundary(from)..text.ceil_char_boundary(to)
}

/// Ends of paragraphs that are not ends of lines. Pages can write them, and the layout library
/// panics when a line contains one between two directions of writing.
const SEPARATORS: [char; 5] = ['\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2029}'];
const LINE_BREAKS: [char; 2] = ['\n', '\r'];

/// Separators are shown as spaces, and so are line breaks if the number of lines is limited. What
/// is `hidden` is left out.
fn without_separators<'a>(request: &Request<'a>, hidden: &Range<usize>) -> Cow<'a, str> {
    let parts = [&request.text[..hidden.start], &request.text[hidden.end..]];
    let is_limited = request.lines != LineMode::Wrap;
    let leaves = |letter: char| {
        SEPARATORS.contains(&letter) || (is_limited && LINE_BREAKS.contains(&letter))
    };
    if hidden.is_empty() && !request.text.contains(leaves) {
        return request.text.into();
    }
    let mut text = String::with_capacity(request.text.len() - hidden.len());
    for letter in parts.into_iter().flat_map(str::chars) {
        if leaves(letter) {
            // Same number of bytes, so that highlighted ranges stay valid.
            text.extend(std::iter::repeat_n(' ', letter.len_utf8()));
        } else {
            text.push(letter);
        }
    }
    text.into()
}

fn line_breaking(lines: LineMode, width: Option<f32>) -> (Wrap, Ellipsize) {
    let limit = EllipsizeHeightLimit::Lines;
    match (lines, width) {
        (LineMode::Single, _) | (_, None) => (Wrap::None, Ellipsize::None),
        (LineMode::Wrap, _) => (Wrap::WordOrGlyph, Ellipsize::None),
        (LineMode::Middle, _) => (Wrap::None, Ellipsize::Middle(limit(1))),
        (LineMode::Start, _) => (Wrap::None, Ellipsize::Start(limit(1))),
        (LineMode::Clamp(1), _) => (Wrap::None, Ellipsize::End(limit(1))),
        (LineMode::Clamp(lines), _) => (Wrap::WordOrGlyph, Ellipsize::End(limit(lines.into()))),
    }
}

fn attributes(family: Family, weight: u16) -> Attrs<'static> {
    match family {
        Family::Sans => Attrs::new()
            .family(cosmic_text::Family::Name(SANS_FAMILY))
            .weight(Weight(weight)),
        // The fixed-width font has a single weight: asking for another would pick another font.
        Family::Mono => Attrs::new().family(cosmic_text::Family::Name(MONO_FAMILY)),
    }
}

fn spans<'t>(text: &'t str, request: &Request<'_>) -> Vec<(&'t str, Attrs<'static>)> {
    let mut spans = Vec::with_capacity(request.bold.len() * 2 + 1);
    let mut position = 0;
    for (range, weight) in request.bold {
        let range = clamp_range(text, range, position);
        if range.is_empty() {
            continue;
        }
        let base = attributes(request.family, request.weight);
        spans.push((&text[position..range.start], base));
        let strong = attributes(request.family, *weight);
        spans.push((&text[range.clone()], strong));
        position = range.end;
    }
    let base = attributes(request.family, request.weight);
    spans.push((&text[position..], base));
    spans.retain(|(part, _)| !part.is_empty());
    spans
}

/// Keeps a range usable whatever the caller sent: in order, inside the text, between characters.
fn clamp_range(text: &str, range: &Range<usize>, from: usize) -> Range<usize> {
    let start = text.ceil_char_boundary(range.start.max(from).min(text.len()));
    let end = text.floor_char_boundary(range.end.min(text.len()));
    start..end.max(start)
}

fn collect(buffer: &Buffer, request: &Request<'_>) -> Paragraph {
    let offsets = line_offsets(&buffer.lines, request.text);
    let hidden = hidden_part(request);
    let mut paragraph = Paragraph::default();
    for run in buffer.layout_runs() {
        let offset = offsets.get(run.line_i).copied().unwrap_or_default();
        let line = collect_line(&run, offset, &hidden);
        paragraph.width = paragraph.width.max(line.width);
        paragraph.height = line.top + line.height;
        let min_width = match request.lines {
            LineMode::Clamp(1) | LineMode::Middle | LineMode::Start => 0.0,
            LineMode::Single => line.width,
            LineMode::Wrap | LineMode::Clamp(_) => longest_word(run.text, &line.glyphs),
        };
        paragraph.min_width = paragraph.min_width.max(min_width);
        if let Some(last) = paragraph.lines.last_mut()
            && last.text_offset == line.text_offset
        {
            last.bytes.end = line.bytes.start;
            last.continues = true;
        }
        paragraph.lines.push(line);
    }
    paragraph
}

/// A text with a `hidden` part has a single line: what follows that part is further in the text
/// than it seems.
fn collect_line(run: &LayoutRun<'_>, text_offset: usize, hidden: &Range<usize>) -> Line {
    let in_text = |byte: usize| byte + if byte > hidden.start { hidden.len() } else { 0 };
    let mut glyphs = run.glyphs.to_vec();
    let left = glyphs.iter().map(|glyph| glyph.x).fold(f32::MAX, f32::min);
    for glyph in &mut glyphs {
        glyph.x -= left;
        // The first letter after the hidden part starts where the last before it ends.
        glyph.start = in_text(glyph.start + 1) - 1;
        glyph.end = in_text(glyph.end);
    }
    let right = glyphs.iter().map(|glyph| glyph.x + glyph.w);
    // The first line of a paragraph has all of it, until another one turns up.
    let first = glyphs.iter().map(|glyph| glyph.start).min().unwrap_or(0);
    Line {
        width: right.fold(0.0, f32::max),
        glyphs,
        text_offset,
        bytes: text_offset + first..text_offset + in_text(run.text.len()),
        continues: false,
        top: run.line_top,
        height: run.line_height,
        baseline: run.line_y,
        rtl: run.rtl,
    }
}

/// Where each paragraph of the buffer starts in the whole text.
fn line_offsets(lines: &[BufferLine], text: &str) -> Vec<usize> {
    let mut position = 0;
    let mut offsets = Vec::with_capacity(lines.len());
    for line in lines {
        offsets.push(position);
        position += line.text().len();
        let rest = text.get(position..).unwrap_or_default();
        if rest.starts_with("\r\n") {
            position += 2;
        } else if let Some(end) = rest.chars().next() {
            position += end.len_utf8();
        }
    }
    offsets
}

fn longest_word(text: &str, glyphs: &[LayoutGlyph]) -> f32 {
    let (mut longest, mut current) = (0.0_f32, 0.0_f32);
    for glyph in glyphs {
        let blank = text
            .get(glyph.start..glyph.end)
            .is_some_and(|cluster| cluster.chars().all(char::is_whitespace));
        current = if blank { 0.0 } else { current + glyph.w };
        longest = longest.max(current);
    }
    longest
}
