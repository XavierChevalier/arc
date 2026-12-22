use super::brand::{FROST, INK};
use super::oklab::{Oklab, lerp, normalized_degrees, shortest_turn};
use super::{Backdrop, Rgb, Scheme, SpaceTheme};

/// The gradient behind the window.
///
/// Always three stops, evenly spread at 0, 0.5 and 1: any two skies can then be blended stop by
/// stop, and the middle one carries the perceptual mix of a two-colour theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub stops: [Rgb; 3],
    /// In degrees, 0 pointing up, clockwise.
    pub angle: f32,
    /// 0 (smooth) to 1 (film grain). Grain is as dark as it is bright: on average, it does not
    /// change the sky a text is read on.
    pub grain: f32,
}

/// Light text needs the sky to stay below this luminance.
const DARK_CEILING: f32 = 0.05;
/// Dark text needs the sky to stay above this luminance.
const LIGHT_FLOOR: f32 = 0.5;
/// Share of the chosen colours in the sky at the lowest and highest intensity.
const STRENGTH: (f32, f32) = (0.14, 0.94);
/// Each half of the gradient is sampled this many times to measure it.
const SAMPLES: u8 = 12;

impl Sky {
    pub(super) fn new(theme: &SpaceTheme, scheme: Scheme) -> Self {
        let strength = lerp(STRENGTH.0, STRENGTH.1, theme.intensity);
        let tone = |color: Rgb| match scheme {
            Scheme::Dark => INK
                .mix(color.no_lighter_than(DARK_CEILING), strength)
                .no_lighter_than(DARK_CEILING),
            Scheme::Light => FROST
                .mix(color.no_darker_than(LIGHT_FLOOR), strength)
                .no_darker_than(LIGHT_FLOOR),
        };
        Self {
            stops: spread(&theme.colors).map(tone),
            angle: theme.angle,
            grain: theme.grain,
        }
    }

    /// The colour at `position` along the gradient, from 0 to 1. Mixed in `OKLab`, as the
    /// renderer does.
    pub fn color_at(&self, position: f32) -> Rgb {
        let [start, middle, end] = self.stops;
        let position = position.clamp(0.0, 1.0) * 2.0;
        if position <= 1.0 {
            start.mix(middle, position)
        } else {
            middle.mix(end, position - 1.0)
        }
    }

    /// The luminances of the whole gradient, each colour being seen `through` some tint.
    pub(super) fn backdrop(&self, through: impl Fn(Rgb) -> Rgb) -> Backdrop {
        (1..=2 * SAMPLES)
            .map(|step| f32::from(step) / f32::from(2 * SAMPLES))
            .map(|position| Backdrop::from(through(self.color_at(position))))
            .fold(through(self.stops[0]).into(), Backdrop::and)
    }

    pub(super) fn blend(&self, to: &Self, t: f32) -> Self {
        let mut stops = self.stops;
        for (stop, target) in stops.iter_mut().zip(to.stops) {
            *stop = stop.mix(target, t);
        }
        Self {
            stops,
            angle: normalized_degrees(self.angle + shortest_turn(self.angle, to.angle) * t),
            grain: lerp(self.grain, to.grain, t),
        }
    }
}

/// Turns one to three colours into three stops.
fn spread(colors: &[Rgb]) -> [Rgb; 3] {
    match *colors {
        [] => spread(&SpaceTheme::default().colors),
        // A single colour still gets the depth of a real sky: brighter on one side.
        [only] => [shaded(only, 0.05), only, shaded(only, -0.05)],
        [first, last] => [first, first.mix(last, 0.5), last],
        [first, middle, last, ..] => [first, middle, last],
    }
}

fn shaded(color: Rgb, by: f32) -> Rgb {
    color.with_lightness(Oklab::from(color).lightness + by)
}
