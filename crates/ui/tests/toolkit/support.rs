use solstice_ui::prelude::*;
use solstice_ui::scene::{Command, Fill, GlyphRun, Quad, Scene};

pub(crate) const RED: Color = color(1.0, 0.0, 0.0);
pub(crate) const GREEN: Color = color(0.0, 1.0, 0.0);
pub(crate) const BLUE: Color = color(0.0, 0.0, 1.0);

const fn color(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

/// A coloured box, easy to spot in a scene.
pub(crate) fn swatch<M>(color: Color) -> Element<M> {
    row().fill(color)
}

pub(crate) fn quads(scene: &Scene) -> Vec<&Quad> {
    let quads = scene.commands.iter().filter_map(|command| match command {
        Command::Quad(quad) => Some(quad),
        _ => None,
    });
    quads.collect()
}

pub(crate) fn quad_filled(scene: &Scene, color: Color) -> Option<&Quad> {
    let filled = Fill::Solid(color);
    quads(scene).into_iter().find(|quad| quad.fill == filled)
}

pub(crate) fn runs(scene: &Scene) -> Vec<&GlyphRun> {
    let runs = scene.commands.iter().filter_map(|command| match command {
        Command::Text(run) => Some(run),
        _ => None,
    });
    runs.collect()
}

/// Rectangles are compared at a hundredth of a pixel.
pub(crate) fn same(a: Rect, b: Rect) -> bool {
    let pairs = [
        (a.x, b.x),
        (a.y, b.y),
        (a.width, b.width),
        (a.height, b.height),
    ];
    pairs.iter().all(|(a, b)| (a - b).abs() < 0.01)
}

#[track_caller]
pub(crate) fn assert_rect(actual: Rect, x: f32, y: f32, width: f32, height: f32) {
    let expected = Rect::new(x, y, width, height);
    assert!(same(actual, expected), "{actual:?} is not {expected:?}");
}
