use crate::element::TextContent;
use crate::geometry::Viewport;
use crate::style::{LineMode, Type};
use crate::text::{Paragraph, Request, TextEngine};
use crate::tree::Node;
use std::sync::Arc;
use taffy::{AvailableSpace, Size};

pub(super) struct MeasuredText {
    pub size: Size<f32>,
    pub baseline: f32,
}

/// A text to measure, and the place to remember how it looks when nothing constrains it.
pub(super) struct TextLeaf<'a> {
    pub content: &'a TextContent,
    pub style: &'a Type,
    pub natural: &'a mut Option<Arc<Paragraph>>,
}

pub(super) fn measure_text(
    leaf: TextLeaf<'_>,
    engine: &mut TextEngine,
    viewport: Viewport,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> MeasuredText {
    let TextLeaf {
        content,
        style,
        natural,
    } = leaf;
    let request = Request::new(&content.text, style, &content.bold);
    let natural = natural.get_or_insert_with(|| engine.natural(&request));
    let natural = natural.clone();
    let limit = known.width.unwrap_or(match available.width {
        AvailableSpace::Definite(width) => width,
        AvailableSpace::MaxContent => f32::INFINITY,
        AvailableSpace::MinContent => natural.min_width,
    });
    let one_line = matches!(
        style.lines,
        LineMode::Single | LineMode::Middle | LineMode::Start | LineMode::Clamp(1)
    );
    let (width, height) = if natural.width <= limit || style.lines == LineMode::Single {
        (natural.width, natural.height)
    } else if one_line {
        // Where the ellipsis goes is a matter for the painter.
        (limit.max(0.0), natural.height)
    } else {
        let fitted = engine.fit(&request, limit);
        (fitted.width, fitted.height)
    };
    MeasuredText {
        size: Size {
            width: known.width.unwrap_or(viewport.snap_up(width)),
            height: known.height.unwrap_or(viewport.snap_up(height)),
        },
        baseline: natural.lines.first().map_or(height, |line| line.baseline),
    }
}

/// The text of a node as it must be painted in `width`.
pub(crate) fn fitted_text<M>(
    node: &mut Node<M>,
    width: f32,
    engine: &mut TextEngine,
    viewport: Viewport,
) -> Option<Arc<Paragraph>> {
    let content = node.content.text()?;
    // Snapping to the pixel grid may have taken up to one pixel from what was measured.
    let width = width + 1.0 / viewport.scale;
    if let Some((known, paragraph)) = &node.measure.fitted
        && *known == width.to_bits()
    {
        return Some(paragraph.clone());
    }
    let request = Request::new(&content.text, &node.style.text, &content.bold);
    let paragraph = engine.fit(&request, width);
    node.measure.fitted = Some((width.to_bits(), paragraph.clone()));
    Some(paragraph)
}
