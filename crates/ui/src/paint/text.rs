use super::content_box;
use crate::element::{Highlight, TextContent};
use crate::geometry::{Viewport, is_empty};
use crate::scene::{Color, Command, Corners, Fill, Glyph, GlyphRun, Quad, Rect, Scene};
use crate::text::{Line, Paragraph};
use crate::tree::Node;
use std::ops::Range;

const HIGHLIGHT_RADIUS: f32 = 3.0;

pub(super) fn paint<M>(
    node: &Node<M>,
    content: &TextContent,
    paragraph: &Paragraph,
    fade: f32,
    viewport: Viewport,
    scene: &mut Scene,
) {
    let area = content_box(node);
    let color = node.style.text.color;
    let mut runs = Runs::new(color.alpha(fade));
    for line in &paragraph.lines {
        let left = area.x + line.indent(area.width, node.style.text.align);
        let band = Rect::new(left, area.y + line.top, line.width.max(1.0), line.height);
        let visible = node.place.transform.apply_rect(band);
        if is_empty(visible.intersect(&node.place.clip)) {
            continue;
        }
        paint_backgrounds(line, content, [left, area.y], scene);
        let pen = (
            left * viewport.scale,
            ((area.y + line.baseline) * viewport.scale).round(),
        );
        for glyph in &line.glyphs {
            let bytes = line.glyph_range(glyph);
            let special = highlight_at(&content.highlights, &bytes).and_then(|h| h.color);
            let physical = glyph.physical(pen, viewport.scale);
            let glyph = Glyph {
                key: physical.cache_key,
                x: physical.x,
                y: physical.y,
            };
            runs.add(glyph, special.unwrap_or(color).alpha(fade));
        }
    }
    runs.finish(scene);
}

fn highlight_at<'c>(
    highlights: &'c [(Range<usize>, Highlight)],
    bytes: &Range<usize>,
) -> Option<&'c Highlight> {
    let found = highlights
        .iter()
        .find(|(range, _)| range.start <= bytes.start && bytes.start < range.end);
    found.map(|(_, highlight)| highlight)
}

fn paint_backgrounds(line: &Line, content: &TextContent, at: [f32; 2], scene: &mut Scene) {
    for (range, highlight) in &content.highlights {
        let Some(background) = highlight.background else {
            continue;
        };
        for rect in line.cover(range) {
            scene.push(Command::Quad(Quad {
                rect: Rect::new(rect.x + at[0], rect.y + at[1], rect.width, rect.height),
                corners: Corners::all(HIGHLIGHT_RADIUS),
                fill: Fill::Solid(background),
                border: None,
                shadow: None,
            }));
        }
    }
}

/// Groups glyphs by colour.
struct Runs {
    color: Color,
    glyphs: Vec<Glyph>,
    done: Vec<GlyphRun>,
}

impl Runs {
    fn new(color: Color) -> Self {
        Self {
            color,
            glyphs: Vec::new(),
            done: Vec::new(),
        }
    }

    fn add(&mut self, glyph: Glyph, color: Color) {
        if color != self.color {
            self.close();
            self.color = color;
        }
        self.glyphs.push(glyph);
    }

    fn close(&mut self) {
        if !self.glyphs.is_empty() {
            self.done.push(GlyphRun {
                glyphs: std::mem::take(&mut self.glyphs).into(),
                color: self.color,
            });
        }
    }

    fn finish(mut self, scene: &mut Scene) {
        self.close();
        for run in self.done {
            scene.push(Command::Text(run));
        }
    }
}
