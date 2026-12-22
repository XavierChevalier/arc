use super::Tokens;
use crate::element::{Element, clockwork, gauge, row};
use crate::motion;
use crate::scene::{Color, Command, Corners, Fill, Quad, Rect, Scene, Stroke};
use crate::style::{LayoutStyle, PaintStyle, percent};
use accesskit::Role;
use std::borrow::Cow;
use std::f32::consts::TAU;

/// One turn of a wait whose end is not known, in milliseconds.
const TURN: f64 = 1400.0;

/// How far a task is, from 0 to 1, or `None` if nobody knows.
pub fn progress_bar<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    done: Option<f32>,
) -> Element<M> {
    const HEIGHT: f32 = 4.0;
    let color = tokens.colors.accent;
    let bar = match done {
        Some(done) => row()
            .key("done")
            .width(percent(done.clamp(0.0, 1.0) * 100.0))
            .height(HEIGHT)
            .radius(HEIGHT / 2.0)
            .fill(color)
            .transition(motion::ROWS),
        None => clockwork(move |clock, rect, scene| paint_shuttle(clock, rect, color, scene))
            .key("waiting")
            .full(),
    };
    described(row(), label, done)
        .height(HEIGHT)
        .radius(HEIGHT / 2.0)
        .fill(tokens.colors.separator)
        .clip()
        .child(bar)
}

/// The same around a circle, for tight places.
pub fn progress_ring<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    done: Option<f32>,
) -> Element<M> {
    let (groove, color) = (tokens.colors.separator, tokens.colors.accent);
    let ring = match done {
        Some(done) => gauge(
            done.clamp(0.0, 1.0),
            motion::ROWS,
            move |done, rect, scene| {
                paint_arc(rect, 0.0, 1.0, groove, scene);
                paint_arc(rect, 0.0, done, color, scene);
            },
        ),
        None => clockwork(move |clock, rect, scene| {
            paint_arc(rect, 0.0, 1.0, groove, scene);
            paint_arc(rect, turn(clock), 0.28, color, scene);
        }),
    };
    described(ring, label, done)
        .square(tokens.shapes.icon)
        .shrink(0.0)
}

fn described<M>(
    element: Element<M>,
    label: impl Into<Cow<'static, str>>,
    done: Option<f32>,
) -> Element<M> {
    let element = element.role(Role::ProgressIndicator).label(label);
    element.when_some(done, |element, done| {
        element.amount(done.clamp(0.0, 1.0), 0.0..=1.0)
    })
}

/// The part of the turn that has passed, from 0 to 1.
#[expect(clippy::cast_possible_truncation, reason = "between 0 and 1")]
fn turn(clock: f64) -> f32 {
    (clock / TURN).fract() as f32
}

/// A piece of the bar that goes through it, slower at the ends.
fn paint_shuttle(clock: f64, rect: Rect, color: Color, scene: &mut Scene) {
    let length = rect.width * 0.35;
    let eased = 0.5 - 0.5 * (turn(clock) * TAU / 2.0).cos();
    let x = rect.x - length + eased * (rect.width + length);
    scene.push(Command::Quad(Quad {
        rect: Rect::new(x, rect.y, length, rect.height),
        corners: Corners::all(rect.height / 2.0),
        fill: Fill::Solid(color),
        border: None,
        shadow: None,
    }));
}

/// A part of the circle inside `rect`, both given in turns, from the top and clockwise.
fn paint_arc(rect: Rect, from: f32, length: f32, color: Color, scene: &mut Scene) {
    let width = (rect.width / 9.0).max(1.5);
    let radius = (rect.width.min(rect.height) - width) / 2.0;
    if length <= 0.0 || radius <= 0.0 {
        return;
    }
    let [x, y] = rect.center();
    // Short enough to look round at any scale of the screen.
    let steps = (length * radius * TAU / 1.5).ceil().max(2.0);
    let point = |step: f32| {
        let (sin, cos) = ((from + length * step / steps) * TAU).sin_cos();
        [x + radius * sin, y - radius * cos]
    };
    let mut points = vec![point(0.0)];
    let mut step = 0.0;
    while step < steps {
        step += 1.0;
        points.push(point(step));
    }
    scene.push(Command::Stroke(Stroke {
        points: points.into(),
        width,
        color,
    }));
}
