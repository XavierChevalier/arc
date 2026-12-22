//! Washing a site with a colour.
//!
//! Nothing is known of the page when the style is written: it may be dark or light, in any
//! colours. So the tint does not replace its colours; two transparent layers over the page blend
//! with them. One multiplies, which turns white into the tint and leaves black alone. The other
//! replaces hue only, which is what shows on dark pages.

use crate::theme::Rgb;

const WHITE: Rgb = Rgb::hex(0xff_ff_ff);
/// The palest grey text that reads comfortably on white (7:1).
const REFERENCE_TEXT: Rgb = Rgb::hex(0x59_59_59);
/// What it must keep once tinted: the limit for body text in WCAG 2.
const MIN_CONTRAST: f32 = 4.5;
/// Perceived lightness given to darker tints. Multiplying by a dark colour is switching the
/// light off: only its hue is wanted.
const MIN_LIGHTNESS: f32 = 0.8;
/// Share of white added to every tint. Links, buttons and pictures have colours of their own,
/// which would drown in a pure tint.
const LEAST_DILUTION: f32 = 0.4;
const DILUTION_STEP: f32 = 0.02;

/// The colour of the multiplying layer: the strongest version of `tint` on which text that was
/// readable still is. `None` when the tint is too pale to show.
pub(super) fn wash(tint: Rgb) -> Option<Rgb> {
    let light = if tint.lightness() < MIN_LIGHTNESS {
        tint.with_lightness(MIN_LIGHTNESS)
    } else {
        tint
    };
    let steps = ((1.0 - LEAST_DILUTION) / DILUTION_STEP).ceil() as u16;
    (0..=steps)
        .map(|step| light.mix(WHITE, LEAST_DILUTION + f32::from(step) * DILUTION_STEP))
        .find(|wash| keeps_text_readable(*wash))
        .filter(|wash| *wash != WHITE)
}

fn keeps_text_readable(wash: Rgb) -> bool {
    multiply(WHITE, wash).contrast(multiply(REFERENCE_TEXT, wash)) >= MIN_CONTRAST
}

/// What `mix-blend-mode: multiply` computes for an opaque layer.
fn multiply(under: Rgb, over: Rgb) -> Rgb {
    let channel = |a: u8, b: u8| ((u16::from(a) * u16::from(b) + 127) / 255) as u8;
    Rgb::new(
        channel(under.r, over.r),
        channel(under.g, over.g),
        channel(under.b, over.b),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_light_tint_is_visible() {
        let wash = wash(Rgb::hex(0xff_8a_5c)).unwrap();
        assert!(wash.r > wash.b + 30, "{wash}");
    }

    #[test]
    fn a_dark_tint_gives_its_hue_without_darkening_the_page() {
        let tint = Rgb::hex(0x10_10_60);
        let wash = wash(tint).unwrap();
        assert!(wash.luminance() > 0.6, "{wash}");
        assert!(wash.b > wash.r, "still blue: {wash}");
    }

    #[test]
    fn a_white_tint_is_no_tint() {
        assert_eq!(wash(WHITE), None);
    }

    proptest! {
        #[test]
        fn readable_text_stays_readable_under_any_tint(
            (r, g, b) in any::<(u8, u8, u8)>(),
            text in 0_u8..=0x59,
        ) {
            if let Some(wash) = wash(Rgb::new(r, g, b)) {
                let background = multiply(WHITE, wash);
                let text = multiply(Rgb::new(text, text, text), wash);
                prop_assert!(background.contrast(text) >= MIN_CONTRAST);
            }
        }
    }
}
