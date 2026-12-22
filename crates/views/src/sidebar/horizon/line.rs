//! The horizon itself: where the light of the space on screen comes from.

use super::LINE;
use super::sight::Sight;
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
    pub sight: Sight,
    /// The first spaces of another profile: what is on the other side does not know the same
    /// sites.
    pub breaks: Vec<usize>,
}

/// The line, then its light. Both move as the suns do: the line under them when there are more than
/// it can hold, the light from one to the other.
pub(super) fn view(ground: Ground, strip: Strip, color: Color, light: Color) -> [Element; 2] {
    let lit = ground.clone();
    let sun = strip.position - ground.sight.first;
    let line = gauge(
        ground.sight.first,
        strip.motion(),
        move |first, rect, scene| {
            let y = rect.bottom() - LINE - 1.0;
            for part in ground.parts(first) {
                let ends = [part.start <= ground.span.start, part.end >= ground.span.end];
                rest(
                    rect.x + part.start..rect.x + part.end,
                    ends,
                    y,
                    color,
                    scene,
                );
            }
        },
    );
    let light = gauge(sun, strip.motion(), move |sun, rect, scene| {
        let y = rect.bottom() - LINE - 1.0;
        let sun = rect.x + lit.start + (sun + 0.5) * lit.slot;
        for part in lit.parts(lit.sight.first) {
            shine(rect.x + part.start..rect.x + part.end, sun, y, light, scene);
        }
    });
    [line.key("line"), light.key("light")]
        .map(|drawn| drawn.absolute().inset(0.0).ignore_pointer().decorative())
}

impl Ground {
    /// The line between two breaks, when this space is in the first slot.
    fn parts(&self, first: f32) -> Vec<Range<f32>> {
        const HOLE: f32 = 4.0;
        let place = |rank: &usize| self.start + (*rank as f32 - first) * self.slot;
        // At the very ends, a break has a slot on one side only.
        let inside = self.start + HOLE..self.start + self.sight.slots as f32 * self.slot - HOLE;
        let breaks = self.breaks.iter().map(place);
        let breaks: Vec<f32> = breaks.filter(|x| inside.contains(x)).collect();
        let starts = std::iter::once(self.span.start).chain(breaks.iter().map(|x| x + HOLE));
        let ends = breaks.iter().map(|x| x - HOLE);
        starts
            .zip(ends.chain(std::iter::once(self.span.end)))
            .map(|(start, end)| start..end)
            .collect()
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
