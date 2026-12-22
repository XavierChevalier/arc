//! The shapes of a board, from bottom to top, as seen through its viewport.
//!
//! Lines are painted, while texts and pictures are elements of their own: the toolkit knows how to
//! write and how to fetch. Neighbours that are painted share one element.

use super::paint::{self, Place};
use crate::Element;
use crate::images::ImageKey;
use crate::look::opaque;
use crate::view::View;
use solstice_application::features::boards::lettering::{self, LINE_HEIGHT};
use solstice_domain::canvas::{Board, Shape, ShapeId, ShapeKind, Viewport};
use solstice_domain::geometry::{Rect as Area, Size};
use solstice_domain::theme::{Rgb, brand};
use solstice_ui::prelude::*;

/// Letters smaller than this are only grey dust, which costs as much as letters.
const READABLE: f32 = 2.0;

/// Everything on screen, except the shape whose text is being typed.
pub(super) fn all(
    view: &View<'_>,
    board: &Board,
    viewport: Viewport,
    size: Size,
    written: Option<ShapeId>,
) -> Vec<Element> {
    let seen = viewport.visible(size);
    let shapes = board.shapes.iter().filter(|shape| {
        let reach = shape.stroke_width.max(paint::arrow_head(shape));
        written != Some(shape.id) && meets(&shape.frame().inset(-reach), &seen)
    });
    let mut layers = Vec::new();
    let mut painted = Vec::new();
    for shape in shapes {
        match &shape.kind {
            ShapeKind::Text { text, font_size } => {
                layers.extend(paint_together(&mut painted, viewport));
                layers.push(lines(shape, text, *font_size, viewport));
            }
            ShapeKind::Image { asset, .. } => {
                layers.extend(paint_together(&mut painted, viewport));
                layers.push(image(
                    view,
                    shape,
                    asset,
                    viewport,
                    ink_on(board.background),
                ));
            }
            _ => painted.push(shape.clone()),
        }
    }
    layers.extend(paint_together(&mut painted, viewport));
    layers
}

fn meets(frame: &Area, seen: &Area) -> bool {
    frame.x <= seen.right()
        && frame.right() >= seen.x
        && frame.y <= seen.bottom()
        && frame.bottom() >= seen.y
}

fn paint_together(shapes: &mut Vec<Shape>, viewport: Viewport) -> Option<Element> {
    let shapes = std::mem::take(shapes);
    (!shapes.is_empty()).then(|| {
        custom(move |area, scene| {
            let place = Place::new(viewport, area);
            for shape in &shapes {
                paint::shape(shape, place, scene);
            }
        })
        .absolute()
        .inset(0.0)
        .ignore_pointer()
    })
}

/// An element over a part of the board.
pub(super) fn over(element: Element, part: Area, viewport: Viewport) -> Element {
    let part = viewport.rect_to_screen(part);
    element
        .absolute()
        .left(part.x)
        .top(part.y)
        .size(part.width, part.height)
}

/// Lines are broken by the core, so that a board looks the same on every computer.
fn lines(shape: &Shape, words: &str, font_size: f32, viewport: Viewport) -> Element {
    let size = font_size * viewport.zoom;
    let block = over(column(), shape.frame(), viewport).ignore_pointer();
    if size < READABLE {
        return block;
    }
    let width = shape.bounds.width;
    let lines = lettering::lines(words, font_size, width).into_iter();
    let block = block.role(Role::Label).label(words.to_owned());
    block.children(lines.map(|line| {
        text(line.to_owned())
            .font(size, size * LINE_HEIGHT)
            .color(opaque(shape.color))
            .single_line()
            .shrink(0.0)
            .decorative()
    }))
}

fn image(view: &View<'_>, shape: &Shape, asset: &str, viewport: Viewport, ink: Color) -> Element {
    let known = view.images.picture(&ImageKey::Asset(asset.to_owned()));
    let tile = match known {
        Some(known) => picture(known.texture),
        // On its way: its place is kept.
        None => row().fill(ink.alpha(0.07)).centered().child(
            icon("image")
                .square((shape.frame().height * viewport.zoom * 0.3).min(28.0))
                .color(ink.alpha(0.45)),
        ),
    };
    over(tile, shape.frame(), viewport)
        .radius(paint::IMAGE_RADIUS * viewport.zoom)
        .ignore_pointer()
}

/// What is always seen on a paper.
pub(super) fn ink_on(paper: Rgb) -> Color {
    opaque(
        if paper.contrast(brand::INK) >= paper.contrast(brand::FROST) {
            brand::INK
        } else {
            brand::FROST
        },
    )
}
