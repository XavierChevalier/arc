//! The colour wheel: seeds of every hue, arranged as in a sunflower, and a handle for each colour
//! of the sky.

use super::Editor;
use crate::Element;
use crate::look::opaque;
use solstice_application::Command;
use solstice_domain::theme::{MAX_COLORS, Rgb, WheelPosition};
use solstice_ui::prelude::*;
use solstice_ui::scene::{Border, Command as Paint, Quad, Scene, Stroke};
use std::rc::Rc;

/// Of the disc where handles go.
const RADIUS: f32 = 72.0;
const HANDLE: f32 = 24.0;
/// The handles at the rim go beyond the disc.
pub(super) const SIDE: f32 = 2.0 * RADIUS + HANDLE;
const SEEDS: u16 = 230;
const SEED: f32 = 7.0;
/// In radians: no two seeds ever line up.
const GOLDEN_ANGLE: f32 = 2.399_963_2;
/// How far an arrow key moves a handle, as a share of the radius.
const STEP: f32 = 0.06;

pub(super) fn view(editor: &Editor<'_>) -> Element {
    let colors = &editor.draft.theme.colors;
    let handles = colors.iter().enumerate();
    let handles = handles.map(|(rank, color)| handle(editor, rank, *color));
    let go = mover(editor);
    let nearest = |known: &[Rgb], place: WheelPosition| {
        let distance = |color: &Rgb| {
            let at = WheelPosition::of(*color);
            (at.x - place.x).hypot(at.y - place.y)
        };
        let ranked = known.iter().map(distance).enumerate();
        ranked
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(0, |(rank, _)| rank)
    };
    let known: Rc<[Rgb]> = colors.as_slice().into();
    let pressed = {
        let (known, go) = (known.clone(), go.clone());
        move |click: Click| {
            let place = place_in(click.bounds, click.position);
            go(nearest(&known, place), place)
        }
    };
    row()
        .key("wheel")
        .square(SIDE)
        .shrink(0.0)
        .role(Role::Group)
        .label(editor.view.words.space_colors())
        .cursor(Cursor::Crosshair)
        .on_press_with(pressed)
        // The handle that came under the press follows the pointer: it is the closest to where the
        // pointer was.
        .on_drag(move |drag| {
            let before = place_in(drag.bounds, drag.position - drag.delta);
            go(
                nearest(&known, within_disc(before)),
                place_in(drag.bounds, drag.position),
            )
        })
        .child(seeds(editor))
        .children(handles)
}

type Mover = Rc<dyn Fn(usize, WheelPosition) -> Command>;

/// Brings a colour to a place of the wheel, without making it lighter or darker.
fn mover(editor: &Editor<'_>) -> Mover {
    let change = editor.changing(|draft, (rank, place): (usize, WheelPosition)| {
        if let Some(color) = draft.theme.colors.get_mut(rank) {
            *color = place.color(color.lightness());
        }
    });
    Rc::new(move |rank, place| change((rank, place)))
}

fn place_in(wheel: Rect, point: Point) -> WheelPosition {
    let [x, y] = wheel.center();
    WheelPosition::new((point.x - x) / RADIUS, (point.y - y) / RADIUS)
}

fn within_disc(place: WheelPosition) -> WheelPosition {
    let reach = place.x.hypot(place.y).max(1.0);
    WheelPosition::new(place.x / reach, place.y / reach)
}

fn handle(editor: &Editor<'_>, rank: usize, color: Rgb) -> Element {
    let colors = editor.tokens.colors;
    let at = WheelPosition::of(color);
    let go = mover(editor);
    let nudge = |x: f32, y: f32| go(rank, WheelPosition::new(at.x + x, at.y + y));
    let [left, right] = [nudge(-STEP, 0.0), nudge(STEP, 0.0)];
    let [up, down] = [nudge(0.0, -STEP), nudge(0.0, STEP)];
    let name = editor.view.words.space_color(rank + 1);
    row()
        .key(("handle", rank as u64))
        .absolute()
        .left(SIDE / 2.0 + at.x * RADIUS - HANDLE / 2.0)
        .top(SIDE / 2.0 + at.y * RADIUS - HANDLE / 2.0)
        .square(HANDLE)
        .radius(HANDLE / 2.0)
        .centered()
        .fill(opaque(color))
        .border(2.5, Color::WHITE)
        .shadow(Shadow {
            color: Color::BLACK.alpha(0.35),
            blur: 6.0,
            spread: 0.5,
            offset: [0.0, 1.5],
        })
        .role(Role::ColorWell)
        .label(name.clone())
        .tooltip(name)
        .value(written(color))
        .cursor(Cursor::Grab)
        .focusable()
        .transition_of([Property::Scale], motion::TOUCH)
        .presence(Presence::fade().scale(0.3), motion::ROWS)
        .when_hovered(|s| s.scale(1.1))
        .when_pressed(|s| s.scale(1.2))
        .when_focus_visible(|s| s.border(3.0, colors.accent))
        .on_key(Key::ArrowLeft, left)
        .on_key(Key::ArrowRight, right)
        .on_key(Key::ArrowUp, up)
        .on_key(Key::ArrowDown, down)
        .on_drag(move |drag| {
            // The handle tells where the middle of the wheel is.
            let [x, y] = drag.bounds.center();
            let x = at.x + (drag.position.x - x) / RADIUS;
            let y = at.y + (drag.position.y - y) / RADIUS;
            go(rank, WheelPosition::new(x, y))
        })
        .child(number(rank, color))
}

/// In the order of the sky, from the top to the horizon.
fn number(rank: usize, below: Rgb) -> Element {
    let ink = if below.lightness() > 0.62 {
        Color::BLACK.alpha(0.75)
    } else {
        Color::WHITE
    };
    text((rank + 1).to_string())
        .font(11.0, 14.0)
        .weight(700)
        .color(ink)
        .single_line()
        .decorative()
}

fn written(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn seeds(editor: &Editor<'_>) -> Element {
    let known = &editor.draft.theme.colors;
    // As light as the sky itself, so that what is seen is what is picked.
    let lightness = known.iter().map(|color| color.lightness()).sum::<f32>();
    let lightness = (lightness / known.len().max(1) as f32).clamp(0.45, 0.85);
    let ribbon: Vec<_> = known
        .iter()
        .map(|color| WheelPosition::of(*color))
        .collect();
    custom(move |rect, scene| {
        let [x, y] = rect.center();
        for seed in 0..SEEDS {
            let place = seed_place(seed);
            let color = opaque(place.color(lightness));
            let center = [x + place.x * RADIUS, y + place.y * RADIUS];
            scene.push(dot(center, SEED, color, None));
        }
        let points: Vec<_> = ribbon
            .iter()
            .map(|at| [x + at.x * RADIUS, y + at.y * RADIUS])
            .collect();
        join(&points, scene);
    })
    .absolute()
    .inset(0.0)
    .decorative()
    .ignore_pointer()
}

/// Seeds grow from the middle, each a golden angle after the previous one: they fill the disc
/// evenly.
fn seed_place(rank: u16) -> WheelPosition {
    let rank = f32::from(rank);
    let reach = ((rank + 0.5) / f32::from(SEEDS)).sqrt();
    let (sin, cos) = (rank * GOLDEN_ANGLE).sin_cos();
    WheelPosition::new(reach * cos, reach * sin)
}

/// The way the sky goes from a colour to the next.
fn join(points: &[[f32; 2]], scene: &mut Scene) {
    if points.len() < 2 || points.len() > MAX_COLORS {
        return;
    }
    for (width, color) in [(4.0, Color::BLACK.alpha(0.18)), (2.0, Color::WHITE)] {
        scene.push(Paint::Stroke(Stroke {
            points: points.into(),
            width,
            color,
        }));
    }
}

pub(super) fn dot(center: [f32; 2], side: f32, color: Color, border: Option<Border>) -> Paint {
    let [x, y] = center;
    Paint::Quad(Quad {
        rect: Rect::new(x - side / 2.0, y - side / 2.0, side, side),
        corners: Corners::all(side / 2.0),
        fill: color.into(),
        border,
        shadow: None,
    })
}
