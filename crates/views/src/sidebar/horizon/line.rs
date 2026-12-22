//! The horizon itself: where the light of the space on screen comes from.

use super::LINE;
use crate::Element;
use crate::sidebar::strip::Strip;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command as Paint, Fill, Quad, Scene};
use std::ops::Range;

/// The line melts into the sky at both ends, over this distance.
const MELT: f32 = 22.0;
/// How far the light goes on each side of the sun.
const LIGHT: f32 = 34.0;

/// What the line needs to know about the spaces that rest on it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ground {
    /// From the left of the sidebar.
    pub span: Range<f32>,
    /// Where the first slot starts.
    pub start: f32,
    pub slot: f32,
    /// The rank of the space in the first slot.
    pub first: usize,
    /// Where another profile begins: what is on the other side does not know the same sites.
    pub breaks: Vec<f32>,
}

pub(super) fn view(ground: Ground, strip: Strip, color: Color, light: Color) -> Element {
    let motion = if strip.held {
        motion::Motion::Instant
    } else {
        motion::SIDEBAR
    };
    gauge(strip.position, motion, move |position, rect, scene| {
        let y = rect.bottom() - LINE - 1.0;
        let sun = ground.start + (position - ground.first as f32 + 0.5) * ground.slot;
        for part in ground.parts() {
            let shifted = rect.x + part.start..rect.x + part.end;
            let ends = [
                part.start <= ground.span.start,
                part.end >= ground.span.end,
            ];
            rest(shifted.clone(), ends, y, color, scene);
            shine(shifted, rect.x + sun, y, light, scene);
        }
    })
    .key("line")
    .absolute()
    .inset(0.0)
    .ignore_pointer()
    .decorative()
}

impl Ground {
    /// The line between two breaks.
    fn parts(&self) -> impl Iterator<Item = Range<f32>> + '_ {
        const HOLE: f32 = 4.0;
        let starts = std::iter::once(self.span.start).chain(self.breaks.iter().map(|x| x + HOLE));
        let ends = self.breaks.iter().map(|x| x - HOLE);
        starts
            .zip(ends.chain(std::iter::once(self.span.end)))
            .map(|(start, end)| start..end)
    }
}

/// The line far from the light.
fn rest(part: Range<f32>, melts: [bool; 2], y: f32, color: Color, scene: &mut Scene) {
    let length = part.end - part.start;
    if length <= 0.0 {
        return;
    }
    let share = (MELT / length).min(0.5);
    let end = |melts: bool| if melts { color.alpha(0.0) } else { color };
    let stops = [
        (0.0, end(melts[0])),
        (share, color),
        (1.0 - share, color),
        (1.0, end(melts[1])),
    ];
    let area = Rect::new(part.start, y, length, 1.0);
    scene.push(bar(area, linear_gradient(90.0, stops)));
}

/// The part of the line that the sun lights.
fn shine(part: Range<f32>, sun: f32, y: f32, light: Color, scene: &mut Scene) {
    let (start, end) = (part.start.max(sun - LIGHT), part.end.min(sun + LIGHT));
    if end <= start {
        return;
    }
    let bright = |x: f32| light.alpha(light.a * (1.0 - (x - sun).abs() / LIGHT).clamp(0.0, 1.0));
    let middle = sun.clamp(start, end);
    let stops = [
        (0.0, bright(start)),
        ((middle - start) / (end - start), bright(middle)),
        (1.0, bright(end)),
    ];
    let area = Rect::new(start, y - 0.5, end - start, 2.0);
    scene.push(bar(area, linear_gradient(90.0, stops)));
}

fn bar(rect: Rect, fill: Fill) -> Paint {
    Paint::Quad(Quad {
        rect,
        corners: Corners::all(rect.height / 2.0),
        fill,
        border: None,
        shadow: None,
    })
}
