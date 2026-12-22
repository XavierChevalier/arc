//! Rectangles, ellipses, arrows and strokes, made of what the renderer knows: rounded rectangles
//! and lines.

use crate::look::opaque;
use solstice_domain::canvas::{Shape, ShapeKind, Viewport};
use solstice_domain::geometry::{Point, Rect as Area};
use solstice_domain::theme::Rgb;
use solstice_ui::prelude::{Color, Corners, Rect};
use solstice_ui::scene::{Border, Command, Fill, Quad, Scene, Stroke};
use std::f32::consts::{PI, TAU};

/// Of the corners of a rectangle, on the board.
const RADIUS: f32 = 10.0;
pub(super) const IMAGE_RADIUS: f32 = 4.0;

/// From the board to the window.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    viewport: Viewport,
    corner: [f32; 2],
}

impl Place {
    /// `area` is where the canvas is in the window.
    pub(super) fn new(viewport: Viewport, area: Rect) -> Self {
        Self {
            viewport,
            corner: [area.x, area.y],
        }
    }

    pub(super) fn point(self, at: Point) -> [f32; 2] {
        let at = self.viewport.to_screen(at);
        [self.corner[0] + at.x, self.corner[1] + at.y]
    }

    pub(super) fn area(self, area: Area) -> Rect {
        let [x, y] = self.point(Point::new(area.x, area.y));
        let zoom = self.viewport.zoom;
        Rect::new(x, y, area.width * zoom, area.height * zoom)
    }

    pub(super) fn length(self, length: f32) -> f32 {
        length * self.viewport.zoom
    }
}

pub(super) fn shape(shape: &Shape, place: Place, scene: &mut Scene) {
    let color = opaque(shape.color);
    let width = place.length(shape.stroke_width);
    match &shape.kind {
        ShapeKind::Rectangle { fill } => {
            // The line is centred on the edge.
            let rect = place.area(shape.frame().inset(-shape.stroke_width / 2.0));
            let radius = place.length(RADIUS).min(rect.width.min(rect.height) / 2.0);
            scene.push(Command::Quad(Quad {
                rect,
                corners: Corners::all(radius),
                fill: filling(*fill),
                border: Some(Border { width, color }),
                shadow: None,
            }));
        }
        ShapeKind::Ellipse { fill } => {
            let frame = place.area(shape.frame());
            if let Some(fill) = fill {
                fill_ellipse(frame, width, opaque(*fill), scene);
            }
            line(ellipse(frame), width, color, scene);
        }
        ShapeKind::Arrow => {
            let (tail, head) = shape.ends();
            let reach = place.length(arrow_head(shape));
            arrow(
                place.point(tail),
                place.point(head),
                reach,
                width,
                color,
                scene,
            );
        }
        ShapeKind::Pen { points } => {
            let origin = Point::new(shape.bounds.x, shape.bounds.y);
            let points: Vec<_> = points
                .iter()
                .map(|point| place.point(origin.offset(*point)))
                .collect();
            line(rounded(&points), width, color, scene);
        }
        ShapeKind::Text { .. } | ShapeKind::Image { .. } => {}
    }
}

fn filling(fill: Option<Rgb>) -> Fill {
    fill.map_or(Color::TRANSPARENT, opaque).into()
}

pub(super) fn line(points: Vec<[f32; 2]>, width: f32, color: Color, scene: &mut Scene) {
    scene.push(Command::Stroke(Stroke {
        points: points.into(),
        // Thinner lines would fade away.
        width: width.max(0.75),
        color,
    }));
}

// --- Arrows ---------------------------------------------------------------------------------------

/// How long the sides of the point of an arrow are, on the board. Nothing for other shapes.
pub(super) fn arrow_head(shape: &Shape) -> f32 {
    if !matches!(shape.kind, ShapeKind::Arrow) {
        return 0.0;
    }
    let (tail, head) = shape.ends();
    (9.0 + 3.0 * shape.stroke_width).min(tail.distance(head) * 0.5)
}

fn arrow(tail: [f32; 2], head: [f32; 2], reach: f32, width: f32, color: Color, scene: &mut Scene) {
    /// Between the line and the sides of its point.
    const OPENING: f32 = 0.55;
    let angle = (tail[1] - head[1]).atan2(tail[0] - head[0]);
    let side = |turn: f32| {
        let (sin, cos) = (angle + turn).sin_cos();
        [head[0] + reach * cos, head[1] + reach * sin]
    };
    line(vec![tail, head], width, color, scene);
    let point = vec![side(OPENING), head, side(-OPENING)];
    line(point, width, color, scene);
}

// --- Ellipses -------------------------------------------------------------------------------------

fn ellipse(frame: Rect) -> Vec<[f32; 2]> {
    let [x, y] = frame.center();
    let (across, down) = (frame.width / 2.0, frame.height / 2.0);
    // Enough for the corners not to be seen.
    let count = ((across.max(down)).sqrt() * 6.0).clamp(24.0, 180.0) as usize;
    (0..=count)
        .map(|step| {
            let (sin, cos) = (step as f32 / count as f32 * TAU).sin_cos();
            [x + across * cos, y + down * sin]
        })
        .collect()
}

/// Bands from top to bottom, whose uneven ends are under the outline.
fn fill_ellipse(frame: Rect, outline: f32, color: Color, scene: &mut Scene) {
    const OVERLAP: f32 = 1.0;
    let middle = frame.center();
    let (across, down) = (frame.width / 2.0, frame.height / 2.0);
    let count = (frame.height / (outline * 0.5).clamp(1.0, 4.0))
        .ceil()
        .max(1.0) as usize;
    let band = frame.height / count as f32;
    for index in 0..count {
        let top = index as f32 * band - down;
        let share = ((top + band / 2.0) / down).clamp(-1.0, 1.0);
        let half = across * (1.0 - share * share).sqrt();
        // Bands go over each other towards the middle, or their soft edges would show.
        let top = if share < 0.0 { top } else { top - OVERLAP };
        let rect = Rect::new(
            middle[0] - half,
            middle[1] + top,
            2.0 * half,
            band + OVERLAP,
        );
        scene.push(Command::Quad(plain(rect, 0.0, color)));
    }
}

pub(super) fn plain(rect: Rect, radius: f32, color: Color) -> Quad {
    Quad {
        rect,
        corners: Corners::all(radius),
        fill: color.into(),
        border: None,
        shadow: None,
    }
}

// --- Strokes --------------------------------------------------------------------------------------

/// A smooth curve through the points that were kept when the stroke was simplified.
fn rounded(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    /// In pixels, between two points of the curve.
    const STEP: f32 = 4.0;
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let mut curve = vec![first];
    for index in 1..points.len() {
        let (from, to) = (points[index - 1], points[index]);
        let before = if index >= 2 { points[index - 2] } else { from };
        let after = points.get(index + 1).copied().unwrap_or(last);
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let steps = (length / STEP).ceil().clamp(1.0, 24.0);
        // A sharp turn was meant: rounding it would make a loop.
        let (start, end) = (pull(before, from, to), pull(from, to, after));
        let mut step = 1.0;
        while step <= steps {
            curve.push(between(from, to, start, end, step / steps));
            step += 1.0;
        }
    }
    curve
}

/// The direction of the curve at `at`, given the points around.
fn pull(before: [f32; 2], at: [f32; 2], after: [f32; 2]) -> [f32; 2] {
    let (arrives, leaves) = (away(before, at), away(at, after));
    let (short, long) = (arrives[2].min(leaves[2]), arrives[2].max(leaves[2]));
    if short <= 0.0 {
        return [0.0; 2];
    }
    let turn = (arrives[0] * leaves[0] + arrives[1] * leaves[1]) / (short * long);
    if turn < (PI * 0.4).cos() {
        return [0.0; 2];
    }
    let direction = [after[0] - before[0], after[1] - before[1]];
    let length = direction[0].hypot(direction[1]);
    // As long as the shortest side: a longer one would overshoot it.
    [direction[0] / length * short, direction[1] / length * short]
}

/// The movement from one point to another, and its length.
fn away(from: [f32; 2], to: [f32; 2]) -> [f32; 3] {
    let by = [to[0] - from[0], to[1] - from[1]];
    [by[0], by[1], by[0].hypot(by[1])]
}

/// Hermite's curve.
fn between(from: [f32; 2], to: [f32; 2], start: [f32; 2], end: [f32; 2], t: f32) -> [f32; 2] {
    let (t2, t3) = (t * t, t * t * t);
    let along = |axis: usize| {
        (2.0 * t3 - 3.0 * t2 + 1.0) * from[axis]
            + (t3 - 2.0 * t2 + t) * start[axis]
            + (3.0 * t2 - 2.0 * t3) * to[axis]
            + (t3 - t2) * end[axis]
    };
    [along(0), along(1)]
}
