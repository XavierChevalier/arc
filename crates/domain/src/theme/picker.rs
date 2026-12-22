//! What the theme editor needs: a colour wheel and colours that go well together.

use super::oklab::{max_chroma, normalized_degrees, shortest_turn};
use super::{Oklab, Oklch, Rgb};

/// A place on a colour wheel of radius 1 centred on the origin, `y` pointing down.
///
/// The angle is the hue, the distance to the centre is the chroma, relative to the strongest one
/// a screen can show: the whole disc is usable at any lightness.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelPosition {
    pub x: f32,
    pub y: f32,
}

impl WheelPosition {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Where a colour sits. Its lightness is not on the wheel: see [`Rgb::lightness`].
    pub fn of(color: Rgb) -> Self {
        let Oklch {
            lightness,
            chroma,
            hue,
        } = color.into();
        // Black and white have no room for chroma: they belong to the centre.
        let strongest = max_chroma(lightness, hue).max(0.004);
        let radius = (chroma / strongest).min(1.0);
        let (sin, cos) = hue.to_radians().sin_cos();
        Self::new(radius * cos, radius * sin)
    }

    /// The colour at this place for a given lightness. Outside of the disc, the nearest colour of
    /// the rim.
    pub fn color(self, lightness: f32) -> Rgb {
        let lightness = lightness.clamp(0.0, 1.0);
        let radius = self.x.hypot(self.y).min(1.0);
        let hue = normalized_degrees(self.y.atan2(self.x).to_degrees());
        Oklch {
            lightness,
            chroma: radius * max_chroma(lightness, hue),
            hue,
        }
        .into()
    }
}

/// How far apart two neighbouring hues of a sky are.
const NEIGHBOUR_TURN: f32 = 46.0;
/// Below this chroma a colour is a grey and its hue means nothing.
const GREY: f32 = 0.025;
/// Hue given to the companion of a grey: the warmth of a low sun.
const WARM_HUE: f32 = 55.0;

/// A colour that goes well with the ones already chosen, to add a second or a third one.
///
/// `None` when there is nothing to accompany or no room for one more.
pub fn companion(colors: &[Rgb]) -> Option<Rgb> {
    match *colors {
        [first] => Some(beside(first.into())),
        [first, second] => Some(completing(first.into(), second.into())),
        _ => None,
    }
}

/// A neighbour on the wheel, towards the warm side as the sky does near the horizon.
fn beside(color: Oklch) -> Rgb {
    if color.chroma < GREY {
        return Oklch {
            lightness: away_from_the_ends(color.lightness),
            chroma: 0.09,
            hue: WARM_HUE,
        }
        .into();
    }
    let turn = if shortest_turn(color.hue, WARM_HUE) >= 0.0 {
        NEIGHBOUR_TURN
    } else {
        -NEIGHBOUR_TURN
    };
    Oklch {
        lightness: away_from_the_ends(color.lightness),
        chroma: color.chroma.max(0.06),
        hue: normalized_degrees(color.hue + turn),
    }
    .into()
}

/// Continues the fan opened by two close hues, or answers two distant ones from across the wheel.
fn completing(first: Oklch, second: Oklch) -> Rgb {
    let turn = shortest_turn(first.hue, second.hue);
    let hue = if turn.abs() < 90.0 {
        let step = turn.abs().max(NEIGHBOUR_TURN / 2.0).copysign(turn);
        second.hue + step
    } else {
        first.hue + turn / 2.0 + 180.0
    };
    let wanted = Oklch {
        lightness: away_from_the_ends(f32::midpoint(first.lightness, second.lightness)),
        chroma: f32::midpoint(first.chroma, second.chroma).max(0.06),
        hue: normalized_degrees(hue),
    };
    let taken = [first, second].map(Oklab::from);
    let far_enough = |color: Rgb| {
        taken
            .iter()
            .all(|other| Oklab::from(color).distance(*other) > DISTINCT)
    };
    // Two greys, or a grey and a colour, can lead back to one of them: move in lightness.
    let candidates = [0.0, 0.12, -0.12, 0.24, -0.24].map(|shift| {
        Rgb::from(Oklch {
            lightness: (wanted.lightness + shift).clamp(0.0, 1.0),
            ..wanted
        })
    });
    candidates
        .into_iter()
        .find(|color| far_enough(*color))
        .unwrap_or(candidates[0])
}

/// Smallest difference at which two colours of a theme are worth having.
const DISTINCT: f32 = 0.04;

/// Near black and white no hue is visible.
fn away_from_the_ends(lightness: f32) -> f32 {
    lightness.clamp(0.35, 0.88)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::brand;
    use proptest::prelude::*;

    fn any_color() -> impl Strategy<Value = Rgb> {
        any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Rgb::new(r, g, b))
    }

    #[test]
    fn greys_sit_at_the_centre_and_vivid_colors_on_the_rim() {
        let radius = |hex| {
            let at = WheelPosition::of(Rgb::hex(hex));
            at.x.hypot(at.y)
        };
        assert!(radius(0x80_80_80) < 0.02);
        assert!(radius(0xff_ff_ff) < 0.1);
        assert!(radius(0x00_00_ff) > 0.98);
    }

    #[test]
    fn the_most_vivid_colors_are_within_reach() {
        for hex in [0xff_00_00, 0x00_ff_00, 0x00_00_ff, 0xff_ff_00, 0x00_ff_ff] {
            let color = Rgb::hex(hex);
            assert_eq!(WheelPosition::of(color).color(color.lightness()), color);
        }
    }

    #[test]
    fn a_pointer_outside_the_wheel_picks_the_rim() {
        let inside = WheelPosition::new(0.0, 1.0).color(0.7);
        assert_eq!(WheelPosition::new(0.0, 9.0).color(0.7), inside);
    }

    #[test]
    fn a_theme_never_grows_past_three_colors() {
        assert_eq!(companion(&[]), None);
        assert_eq!(companion(&[brand::EMBER, brand::DUSK, brand::TIDE]), None);
    }

    #[test]
    fn a_blue_sky_is_joined_by_a_different_neighbouring_hue() {
        let blue = Rgb::hex(0x2b_7f_d1);
        let joined = companion(&[blue]).unwrap();
        let turn = shortest_turn(Oklch::from(blue).hue, Oklch::from(joined).hue).abs();
        assert!((30.0..60.0).contains(&turn), "{joined} is {turn} away");
    }

    #[test]
    fn a_third_colour_goes_on_in_the_direction_of_the_first_two() {
        let hue = |hex| Oklch::from(Rgb::hex(hex)).hue;
        for (first, second) in [(0xe0_50_60, 0xe0_90_40), (0xe0_90_40, 0xe0_50_60)] {
            let third = companion(&[Rgb::hex(first), Rgb::hex(second)]).unwrap();
            let opened = shortest_turn(hue(first), hue(second));
            let turn = shortest_turn(hue(second), Oklch::from(third).hue);
            assert!(opened * turn > 0.0, "{opened} then {turn}");
        }
    }

    /// By how much the rim moves between two hues that a screen does not tell apart. Nothing nearly
    /// everywhere, but close to pure blue half a degree is worth a fifth of the wheel.
    fn steepness(lightness: f32, hue: f32) -> f32 {
        let rims = [-0.5, 0.0, 0.5].map(|turn| max_chroma(lightness, hue + turn));
        let [least, most] = [f32::min, f32::max].map(|pick| rims.into_iter().reduce(pick).unwrap());
        1.0 - least / most
    }

    #[test]
    fn the_rim_is_only_steep_next_to_pure_blue() {
        let steep = |hue: f32| (40..85).any(|it| steepness(it as f32 / 100.0, hue) > 0.05);
        let hues: Vec<f32> = (0_u16..360)
            .map(f32::from)
            .filter(|hue| steep(*hue))
            .collect();
        assert!(hues.contains(&264.0), "{hues:?}");
        assert!(
            hues.iter().all(|hue| (258.0..266.0).contains(hue)),
            "{hues:?}"
        );
    }

    proptest! {
        #[test]
        fn a_color_is_found_again_from_its_place_on_the_wheel(color in any_color()) {
            prop_assert_eq!(WheelPosition::of(color).color(color.lightness()), color);
        }

        #[test]
        fn a_place_is_found_again_from_its_color(
            angle in 0.0_f32..std::f32::consts::TAU,
            radius in 0.0_f32..1.0,
            lightness in 0.4_f32..0.85,
        ) {
            let place = WheelPosition::new(radius * angle.cos(), radius * angle.sin());
            let found = WheelPosition::of(place.color(lightness));
            let distance = (place.x - found.x).hypot(place.y - found.y);
            let allowed = 0.08 + steepness(lightness, angle.to_degrees());
            prop_assert!(distance < allowed, "{place:?} became {found:?}");
        }

        #[test]
        fn companions_never_repeat_a_color_already_there(
            first in any_color(),
            second in any_color(),
        ) {
            let different = |a: Rgb, b: Rgb| Oklab::from(a).distance(b.into()) > 0.03;
            let joined = companion(&[first]).unwrap();
            prop_assert!(different(joined, first), "{first} was given {joined}");
            let third = companion(&[first, second]).unwrap();
            prop_assert!(different(third, first) && different(third, second),
                "{first} and {second} were given {third}");
        }
    }
}
