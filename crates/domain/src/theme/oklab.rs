//! `OKLab` and its polar form `OKLCH`: spaces where equal distances look equally different.

use super::Rgb;

/// Lightness from 0 to 1; `a` goes from green to red, `b` from blue to yellow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    pub lightness: f32,
    pub a: f32,
    pub b: f32,
}

/// The same colour as lightness, chroma (0 is grey) and hue, in degrees from 0 to 360.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub lightness: f32,
    pub chroma: f32,
    pub hue: f32,
}

/// Channels out of range by less than half an 8-bit step come from rounding, not from an
/// impossible colour.
const ROUNDING: f32 = 0.000_1;
/// Channels may also be out of range by this share of the strongest one. It cannot be seen, and
/// without it pure blue is out of reach: a little less chroma at the same hue already falls just
/// outside of what a screen can show.
const GAMUT_SLACK: f32 = 0.002;
/// Enough halvings to be well below one 8-bit step.
pub(super) const BISECTIONS: u32 = 18;

impl Rgb {
    /// Red, green and blue proportional to light, from 0 to 1.
    pub fn linear(self) -> [f32; 3] {
        [self.r, self.g, self.b].map(|channel| {
            let value = f32::from(channel) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    /// Channels out of range are clamped.
    pub fn from_linear(channels: [f32; 3]) -> Self {
        let [r, g, b] = channels.map(|value| {
            let value = value.clamp(0.0, 1.0);
            let encoded = if value <= 0.003_130_8 {
                value * 12.92
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        });
        Self::new(r, g, b)
    }

    /// Goes from `self` to `other` without the muddy middle of an sRGB mix. `t` is clamped.
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let (from, to) = (Oklab::from(self), Oklab::from(other));
        Oklab {
            lightness: lerp(from.lightness, to.lightness, t),
            a: lerp(from.a, to.a, t),
            b: lerp(from.b, to.b, t),
        }
        .into()
    }

    /// Same hue, new lightness; chroma gives way when the result would not be displayable.
    #[must_use]
    pub fn with_lightness(self, lightness: f32) -> Self {
        Oklch {
            lightness: lightness.clamp(0.0, 1.0),
            ..Oklch::from(self)
        }
        .into()
    }

    /// Perceived lightness, from 0 to 1.
    pub fn lightness(self) -> f32 {
        Oklab::from(self).lightness
    }
}

impl Oklab {
    /// Perceived difference; about 0.02 is just noticeable side by side.
    pub fn distance(self, other: Self) -> f32 {
        let (l, a, b) = (
            self.lightness - other.lightness,
            self.a - other.a,
            self.b - other.b,
        );
        (l * l + a * a + b * b).sqrt()
    }

    fn to_linear(self) -> [f32; 3] {
        let Self { lightness, a, b } = self;
        let long = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let medium = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let short = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short,
            -1.268_438 * long + 2.609_757_4 * medium - 0.341_319_38 * short,
            -0.004_196_086_3 * long - 0.703_418_6 * medium + 1.707_614_7 * short,
        ]
    }

    fn is_displayable(self) -> bool {
        let channels = self.to_linear();
        let strongest = channels.into_iter().fold(0.0, f32::max);
        let least = -ROUNDING - GAMUT_SLACK * strongest;
        channels.into_iter().all(|channel| channel >= least) && strongest <= 1.0 + GAMUT_SLACK
    }
}

impl From<Rgb> for Oklab {
    fn from(color: Rgb) -> Self {
        let [r, g, b] = color.linear();
        let long = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let medium = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let short = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        Self {
            lightness: 0.210_454_26 * long + 0.793_617_8 * medium - 0.004_072_047 * short,
            a: 1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short,
            b: 0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short,
        }
    }
}

impl From<Oklab> for Rgb {
    /// Channels out of range are clamped, which may shift the hue: go through [`Oklch`] when the
    /// colour was not made from displayable ones.
    fn from(color: Oklab) -> Self {
        Self::from_linear(color.to_linear())
    }
}

impl From<Oklab> for Oklch {
    fn from(color: Oklab) -> Self {
        Self {
            lightness: color.lightness,
            chroma: color.a.hypot(color.b),
            hue: normalized_degrees(color.b.atan2(color.a).to_degrees()),
        }
    }
}

impl From<Oklch> for Oklab {
    fn from(color: Oklch) -> Self {
        let (sin, cos) = color.hue.to_radians().sin_cos();
        Self {
            lightness: color.lightness,
            a: color.chroma * cos,
            b: color.chroma * sin,
        }
    }
}

impl From<Rgb> for Oklch {
    fn from(color: Rgb) -> Self {
        Oklab::from(color).into()
    }
}

impl From<Oklch> for Rgb {
    /// Keeps lightness and hue, and lowers chroma as far as the screen requires.
    fn from(color: Oklch) -> Self {
        if Oklab::from(color).is_displayable() {
            return Oklab::from(color).into();
        }
        let chroma = max_chroma(color.lightness, color.hue).min(color.chroma);
        Oklab::from(Oklch { chroma, ..color }).into()
    }
}

/// The strongest chroma a screen can show at this lightness and hue.
pub(super) fn max_chroma(lightness: f32, hue: f32) -> f32 {
    // No sRGB colour reaches this chroma.
    let (mut inside, mut outside) = (0.0, 0.4);
    for _ in 0..BISECTIONS {
        let chroma = f32::midpoint(inside, outside);
        let candidate = Oklch {
            lightness,
            chroma,
            hue,
        };
        if Oklab::from(candidate).is_displayable() {
            inside = chroma;
        } else {
            outside = chroma;
        }
    }
    inside
}

pub(super) fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

/// Brings an angle into 0..360.
pub(super) fn normalized_degrees(angle: f32) -> f32 {
    let turned = angle.rem_euclid(360.0);
    // Rounding can turn a tiny negative angle into exactly 360.
    if turned >= 360.0 { 0.0 } else { turned }
}

/// The signed way from one angle to another, at most half a turn.
pub(super) fn shortest_turn(from: f32, to: f32) -> f32 {
    let turn = normalized_degrees(to - from);
    if turn > 180.0 { turn - 360.0 } else { turn }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const WHITE: Rgb = Rgb::hex(0xff_ff_ff);
    const BLACK: Rgb = Rgb::hex(0x00_00_00);

    #[test]
    fn white_and_black_sit_at_both_ends_of_lightness_without_chroma() {
        for (color, lightness) in [(WHITE, 1.0), (BLACK, 0.0)] {
            let polar = Oklch::from(color);
            assert!((polar.lightness - lightness).abs() < 1e-3, "{polar:?}");
            assert!(polar.chroma < 1e-3, "{polar:?}");
        }
    }

    #[test]
    fn primaries_match_the_published_reference_values() {
        // From the table of the original `OKLab` article, for pure sRGB red.
        let red = Oklab::from(Rgb::hex(0xff_00_00));
        assert!((red.lightness - 0.628).abs() < 1e-3, "{red:?}");
        assert!((red.a - 0.225).abs() < 1e-3, "{red:?}");
        assert!((red.b - 0.126).abs() < 1e-3, "{red:?}");
    }

    #[test]
    fn mixing_blue_and_yellow_stays_clear_of_grey_mud() {
        let middle = Rgb::hex(0x1a_4d_ff).mix(Rgb::hex(0xff_e1_33), 0.5);
        let ends = [0x1a_4d_ff, 0xff_e1_33].map(|hex| Rgb::hex(hex).lightness());
        let expected = f32::midpoint(ends[0], ends[1]);
        assert!((middle.lightness() - expected).abs() < 0.02);
    }

    #[test]
    fn an_impossible_chroma_is_lowered_without_touching_hue_or_lightness() {
        let wanted = Oklch {
            lightness: 0.7,
            chroma: 0.39,
            hue: 200.0,
        };
        let shown = Oklch::from(Rgb::from(wanted));
        assert!((shown.lightness - 0.7).abs() < 0.01, "{shown:?}");
        assert!(shortest_turn(200.0, shown.hue).abs() < 3.0, "{shown:?}");
        assert!(shown.chroma > 0.05, "{shown:?}");
    }

    #[test]
    fn turns_take_the_short_way_round() {
        assert!((shortest_turn(350.0, 10.0) - 20.0).abs() < 1e-4);
        assert!((shortest_turn(10.0, 350.0) + 20.0).abs() < 1e-4);
    }

    fn any_color() -> impl Strategy<Value = Rgb> {
        any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Rgb::new(r, g, b))
    }

    proptest! {
        #[test]
        fn every_color_survives_a_round_trip(color in any_color()) {
            prop_assert_eq!(Rgb::from_linear(color.linear()), color);
            prop_assert_eq!(Rgb::from(Oklab::from(color)), color);
            prop_assert_eq!(Rgb::from(Oklch::from(color)), color);
        }

        #[test]
        fn mixing_is_exact_at_both_ends(from in any_color(), to in any_color()) {
            prop_assert_eq!(from.mix(to, 0.0), from);
            prop_assert_eq!(from.mix(to, 1.0), to);
            prop_assert_eq!(from.mix(from, 0.37), from);
        }

        #[test]
        // Eight bits per channel are too coarse closer to black.
        fn changing_lightness_reaches_it(color in any_color(), lightness in 0.15_f32..1.0) {
            let changed = color.with_lightness(lightness);
            prop_assert!((changed.lightness() - lightness).abs() < 0.03, "{changed}");
        }

        #[test]
        fn an_angle_always_lands_in_a_single_turn(angle in -1e6_f32..1e6) {
            prop_assert!((0.0..360.0).contains(&normalized_degrees(angle)));
        }
    }
}
