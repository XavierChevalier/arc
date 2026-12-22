use super::{content_box, text};
use crate::element::{FieldText, Highlight, TextContent};
use crate::geometry::Viewport;
use crate::scene::{Color, Command, Corners, Fill, Quad, Rect, Scene};
use crate::text::{CaretMap, Paragraph};
use crate::tree::Node;

const CARET: f32 = 1.5;

/// Paints what is selected, the text, then the caret.
pub(super) fn paint<M>(
    node: &Node<M>,
    field: &FieldText,
    paragraph: &Paragraph,
    viewport: Viewport,
    scene: &mut Scene,
) {
    let area = content_box(node);
    let map = CaretMap {
        paragraph,
        text: &field.content.text,
        width: area.width,
        align: node.style.text.align,
    };
    let color = node.style.text.color;
    let place = |rect: Rect| Rect {
        x: rect.x + area.x,
        y: rect.y + area.y,
        ..rect
    };
    let selection = field.colors.selection.unwrap_or(color.alpha(0.22));
    for rect in map.cover(&field.selection) {
        scene.push(filled(place(rect), 2.0, selection));
    }
    let hint = field.colors.hint.unwrap_or(color.alpha(0.5));
    text::paint(
        node,
        &hinted(&field.content, hint),
        paragraph,
        1.0,
        viewport,
        scene,
    );
    for rect in map.cover(&field.underline) {
        let line = Rect::new(rect.x, rect.bottom() - 2.0, rect.width, 1.0);
        scene.push(filled(crisp(place(line), viewport), 0.0, color));
    }
    if let Some(caret) = field.caret {
        let caret = place(map.caret(caret));
        // Astride the limit between two letters, rather than on the second one.
        let caret = Rect {
            x: (caret.x - CARET / 2.0).max(area.x),
            width: CARET,
            ..caret
        };
        let color = field.colors.caret.unwrap_or(color);
        scene.push(filled(crisp(caret, viewport), 0.0, color));
    }
}

/// The text with the colour of its hints, which depends on the colour of the text.
fn hinted(content: &TextContent, color: Color) -> TextContent {
    let mut content = content.clone();
    for (_, highlight) in &mut content.highlights {
        *highlight = Highlight {
            color: Some(color),
            ..Highlight::default()
        };
    }
    content
}

/// Puts a thin line on whole pixels, at least one of them.
fn crisp(rect: Rect, viewport: Viewport) -> Rect {
    let pixel = 1.0 / viewport.scale;
    Rect::new(
        viewport.snap(rect.x),
        viewport.snap(rect.y),
        viewport.snap(rect.width).max(pixel),
        viewport.snap(rect.height).max(pixel),
    )
}

fn filled(rect: Rect, radius: f32, color: Color) -> Command {
    Command::Quad(Quad {
        rect,
        corners: Corners::all(radius),
        fill: Fill::Solid(color),
        border: None,
        shadow: None,
    })
}
