//! Legibility as defined by WCAG 2: relative luminance and contrast ratio.

use super::Rgb;
use super::oklab::BISECTIONS;

/// Light scattered by the screen itself, from the WCAG formula.
const FLARE: f32 = 0.05;

impl Rgb {
    /// Relative luminance, from 0 (black) to 1 (white).
    pub fn luminance(self) -> f32 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// From 1 (identical) to 21 (black on white).
    pub fn contrast(self, other: Self) -> f32 {
        ratio(self.luminance(), other.luminance())
    }

    /// The nearest colour of the same hue whose luminance is at most `ceiling`.
    #[must_use]
    pub(super) fn no_lighter_than(self, ceiling: f32) -> Self {
        self.nudged(Direction::Darker, |color| color.luminance() <= ceiling)
    }

    /// The nearest colour of the same hue whose luminance is at least `floor`.
    #[must_use]
    pub(super) fn no_darker_than(self, floor: f32) -> Self {
        self.nudged(Direction::Lighter, |color| color.luminance() >= floor)
    }

    /// Moves lightness as little as possible until `accept` holds. The extreme of the direction,
    /// black or white, is the answer of last resort.
    fn nudged(self, direction: Direction, accept: impl Fn(Self) -> bool) -> Self {
        if accept(self) {
            return self;
        }
        let (mut refused, mut accepted) = match direction {
            Direction::Lighter => (self.lightness(), 1.0),
            Direction::Darker => (self.lightness(), 0.0),
        };
        for _ in 0..BISECTIONS {
            let lightness = f32::midpoint(refused, accepted);
            if accept(self.with_lightness(lightness)) {
                accepted = lightness;
            } else {
                refused = lightness;
            }
        }
        self.with_lightness(accepted)
    }
}

fn ratio(a: f32, b: f32) -> f32 {
    (a.max(b) + FLARE) / (a.min(b) + FLARE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Lighter,
    Darker,
}

/// The luminances found behind a text, from the darkest to the lightest. Whatever lies between
/// two colours of a gradient is part of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    darkest: f32,
    lightest: f32,
}

impl Backdrop {
    /// `None` when there is no colour at all.
    pub fn of(colors: impl IntoIterator<Item = Rgb>) -> Option<Self> {
        colors.into_iter().map(Self::from).reduce(Self::and)
    }

    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            darkest: self.darkest.min(other.darkest),
            lightest: self.lightest.max(other.lightest),
        }
    }

    /// The contrast of `text` where it is hardest to read.
    pub fn worst_contrast(self, text: Rgb) -> f32 {
        let luminance = text.luminance();
        if (self.darkest..=self.lightest).contains(&luminance) {
            return 1.0;
        }
        ratio(luminance, self.darkest).min(ratio(luminance, self.lightest))
    }

    /// Whether light text has more room for contrast than dark text.
    fn calls_for_light_text(self) -> bool {
        ratio(1.0, self.lightest) >= ratio(0.0, self.darkest)
    }
}

impl From<Rgb> for Backdrop {
    fn from(color: Rgb) -> Self {
        let luminance = color.luminance();
        Self {
            darkest: luminance,
            lightest: luminance,
        }
    }
}

/// The colour closest to `wanted` that reaches `ratio` everywhere on `backdrop`.
///
/// Keeps the hue and changes the lightness. When even black or white cannot reach the ratio,
/// because the backdrop spans too much, the better of the two is returned.
#[must_use]
pub fn readable(wanted: Rgb, backdrop: Backdrop, ratio: f32) -> Rgb {
    let direction = if backdrop.calls_for_light_text() {
        Direction::Lighter
    } else {
        Direction::Darker
    };
    wanted.nudged(direction, |color| backdrop.worst_contrast(color) >= ratio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const WHITE: Rgb = Rgb::hex(0xff_ff_ff);
    const BLACK: Rgb = Rgb::hex(0x00_00_00);

    #[test]
    fn black_on_white_has_the_highest_contrast() {
        assert!((BLACK.contrast(WHITE) - 21.0).abs() < 0.01);
        assert!((WHITE.contrast(WHITE) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_well_known_grey_is_just_readable_on_white() {
        assert!(Rgb::hex(0x76_76_76).contrast(WHITE) >= 4.5);
        assert!(Rgb::hex(0x77_77_77).contrast(WHITE) < 4.5);
    }

    #[test]
    fn a_text_as_bright_as_part_of_the_backdrop_has_no_contrast() {
        let backdrop = Backdrop::from(BLACK).and(WHITE.into());
        assert!((backdrop.worst_contrast(Rgb::hex(0x80_80_80)) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_color_already_readable_is_left_alone() {
        let ember = Rgb::hex(0xff_8a_5c);
        assert_eq!(readable(ember, BLACK.into(), 4.5), ember);
    }

    #[test]
    fn a_pale_color_is_darkened_on_white_but_no_more_than_needed() {
        let text = readable(Rgb::hex(0xff_8a_5c), WHITE.into(), 4.5);
        let contrast = text.contrast(WHITE);
        assert!((4.5..4.7).contains(&contrast), "{text} has {contrast}");
    }

    #[test]
    fn an_impossible_ratio_gives_the_best_extreme() {
        assert_eq!(readable(WHITE, Rgb::hex(0x80_80_80).into(), 21.0), BLACK);
    }

    proptest! {
        #[test]
        fn any_color_can_be_made_readable_on_any_plain_backdrop(
            wanted: (u8, u8, u8),
            behind: (u8, u8, u8),
        ) {
            let wanted = Rgb::new(wanted.0, wanted.1, wanted.2);
            let behind = Rgb::new(behind.0, behind.1, behind.2);
            prop_assert!(readable(wanted, behind.into(), 4.5).contrast(behind) >= 4.5);
        }
    }
}
