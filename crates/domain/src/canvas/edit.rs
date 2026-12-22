//! The changes a user can make to a board.

use super::{Shape, ShapeId, ShapeKind};
use crate::geometry::{Point, Rect, Size};
use crate::theme::Rgb;

/// Unknown ids are ignored: the shape may have been deleted in the meantime.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Puts new shapes on top. Their ids do not matter, the board gives them new ones: shapes
    /// copied from anywhere can be pasted.
    Add(Vec<Shape>),
    Delete(Vec<ShapeId>),
    /// Copies shapes on top of the others, `by` some distance away.
    Duplicate {
        ids: Vec<ShapeId>,
        by: Point,
    },
    Move {
        ids: Vec<ShapeId>,
        by: Point,
    },
    /// Stretches shapes together, as `from` becomes `to`.
    Resize {
        ids: Vec<ShapeId>,
        from: Rect,
        to: Rect,
    },
    /// Places both ends of an arrow.
    Aim {
        id: ShapeId,
        tail: Point,
        head: Point,
    },
    Write {
        id: ShapeId,
        text: String,
    },
    /// Gives a text the room its lines take. Unlike [`Self::Resize`], letters keep their size.
    Fit {
        id: ShapeId,
        size: Size,
    },
    Restyle {
        ids: Vec<ShapeId>,
        style: Style,
    },
    Reorder {
        ids: Vec<ShapeId>,
        to: Order,
    },
    Background(Rgb),
}

/// Applies to the shapes that have such a thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Color(Rgb),
    Fill(Option<Rgb>),
    StrokeWidth(f32),
    FontSize(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    Front,
    Back,
    /// One step up.
    Forward,
    /// One step down.
    Backward,
}

impl Edit {
    /// The existing shapes it is about.
    pub(super) fn targets(&self) -> &[ShapeId] {
        match self {
            Self::Add(_) | Self::Background(_) | Self::Duplicate { .. } => &[],
            Self::Delete(ids)
            | Self::Move { ids, .. }
            | Self::Resize { ids, .. }
            | Self::Restyle { ids, .. }
            | Self::Reorder { ids, .. } => ids,
            Self::Aim { id, .. } | Self::Write { id, .. } | Self::Fit { id, .. } => {
                std::slice::from_ref(id)
            }
        }
    }

    pub(super) fn perform(self, shapes: &mut Vec<Shape>, background: &mut Rgb) {
        match self {
            Self::Add(new) => add(shapes, new),
            Self::Delete(ids) => shapes.retain(|shape| !ids.contains(&shape.id)),
            Self::Duplicate { ids, by } => {
                let copies = shapes
                    .iter()
                    .filter(|shape| ids.contains(&shape.id))
                    .map(|shape| Shape {
                        bounds: shape.bounds.translated(by),
                        ..shape.clone()
                    })
                    .collect();
                add(shapes, copies);
            }
            Self::Move { ids, by } => change(shapes, &ids, |shape| {
                shape.bounds = shape.bounds.translated(by);
            }),
            Self::Resize { ids, from, to } => {
                change(shapes, &ids, |shape| shape.stretch(from, to));
            }
            Self::Aim { id, tail, head } => change(shapes, &[id], |shape| {
                if matches!(shape.kind, ShapeKind::Arrow) {
                    shape.bounds = Rect::new(tail.x, tail.y, head.x - tail.x, head.y - tail.y);
                }
            }),
            Self::Write { id, text } => change(shapes, &[id], |shape| {
                if let ShapeKind::Text { text: old, .. } = &mut shape.kind {
                    old.clone_from(&text);
                }
            }),
            Self::Fit { id, size } => change(shapes, &[id], |shape| {
                if matches!(shape.kind, ShapeKind::Text { .. }) {
                    shape.bounds.width = size.width;
                    shape.bounds.height = size.height;
                }
            }),
            Self::Restyle { ids, style } => change(shapes, &ids, |shape| shape.restyle(style)),
            Self::Reorder { ids, to } => reorder(shapes, &ids, to),
            Self::Background(color) => *background = color,
        }
    }
}

impl Shape {
    fn stretch(&mut self, from: Rect, to: Rect) {
        let scale = |from: f32, to: f32| {
            if from.abs() > f32::EPSILON {
                to / from
            } else {
                1.0
            }
        };
        let across = scale(from.width, to.width);
        let down = scale(from.height, to.height);
        self.bounds = Rect::new(
            to.x + (self.bounds.x - from.x) * across,
            to.y + (self.bounds.y - from.y) * down,
            self.bounds.width * across,
            self.bounds.height * down,
        );
        match &mut self.kind {
            ShapeKind::Pen { points } => {
                for point in points {
                    *point = Point::new(point.x * across, point.y * down);
                }
            }
            // Letters follow the height: pulling a side only changes where lines break.
            ShapeKind::Text { font_size, .. } => *font_size *= down.abs(),
            _ => {}
        }
    }

    fn restyle(&mut self, style: Style) {
        match (style, &mut self.kind) {
            (Style::Color(color), _) => self.color = color,
            (Style::StrokeWidth(width), _) => self.stroke_width = width.max(0.0),
            (Style::Fill(new), ShapeKind::Rectangle { fill } | ShapeKind::Ellipse { fill }) => {
                *fill = new;
            }
            (Style::FontSize(size), ShapeKind::Text { font_size, .. }) => {
                *font_size = size.max(1.0);
            }
            _ => {}
        }
    }

    /// A coordinate that is not a number would spread to everything computed from it.
    pub(super) fn is_sound(&self) -> bool {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.bounds;
        let inner = match &self.kind {
            ShapeKind::Pen { points } => points.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
            ShapeKind::Text { font_size, .. } => font_size.is_finite(),
            _ => true,
        };
        inner
            && [x, y, width, height, self.stroke_width]
                .iter()
                .all(|value| value.is_finite())
    }
}

fn add(shapes: &mut Vec<Shape>, new: Vec<Shape>) {
    let first = next_id(shapes);
    shapes.extend(new.into_iter().zip(0..).map(|(shape, index)| Shape {
        id: first.saturating_add(index),
        ..shape
    }));
}

pub(super) fn next_id(shapes: &[Shape]) -> ShapeId {
    shapes
        .iter()
        .map(|shape| shape.id)
        .max()
        .map_or(1, |highest| highest.saturating_add(1))
}

fn change(shapes: &mut [Shape], ids: &[ShapeId], mut apply: impl FnMut(&mut Shape)) {
    for shape in shapes.iter_mut().filter(|shape| ids.contains(&shape.id)) {
        apply(shape);
    }
}

/// The shapes that move keep their order among themselves.
fn reorder(shapes: &mut [Shape], ids: &[ShapeId], to: Order) {
    let moves = |shape: &Shape| ids.contains(&shape.id);
    match to {
        // Stable sorts: false comes before true.
        Order::Front => shapes.sort_by_key(moves),
        Order::Back => shapes.sort_by_key(|shape| !moves(shape)),
        Order::Forward => {
            for below in (1..shapes.len()).rev().map(|above| above - 1) {
                if moves(&shapes[below]) && !moves(&shapes[below + 1]) {
                    shapes.swap(below, below + 1);
                }
            }
        }
        Order::Backward => {
            for above in 1..shapes.len() {
                if moves(&shapes[above]) && !moves(&shapes[above - 1]) {
                    shapes.swap(above, above - 1);
                }
            }
        }
    }
}
