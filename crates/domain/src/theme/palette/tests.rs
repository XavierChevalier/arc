use super::*;
use crate::theme::{Appearance, Oklab, PRESETS};
use proptest::prelude::*;

fn any_theme() -> impl Strategy<Value = SpaceTheme> {
    let color = any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Rgb::new(r, g, b));
    (
        prop::collection::vec(color, 1..=3),
        0.0_f32..360.0,
        0.0_f32..=1.0,
        0.0_f32..=1.0,
    )
        .prop_map(|(colors, angle, intensity, grain)| SpaceTheme {
            colors,
            angle,
            intensity,
            grain,
            appearance: Appearance::Auto,
        })
}

fn any_scheme() -> impl Strategy<Value = Scheme> {
    prop_oneof![Just(Scheme::Light), Just(Scheme::Dark)]
}

/// Everything a text can be written on where the sky has the colour `sky`.
fn grounds(palette: &Palette, sky: Rgb) -> Vec<Rgb> {
    let on_surface = palette.surface.over(sky);
    let mut grounds = vec![sky, on_surface, palette.panel];
    for tint in [palette.hover, palette.pressed, palette.selected] {
        grounds.extend([sky, on_surface, palette.panel].map(|below| tint.over(below)));
    }
    grounds
}

fn assert_text_is_readable(palette: &Palette, position: f32) -> Result<(), TestCaseError> {
    let TextColors {
        primary,
        secondary,
        disabled,
    } = palette.text;
    for ground in grounds(palette, palette.sky.color_at(position)) {
        for (text, least) in [(primary, 4.5), (secondary, 4.5), (disabled, 3.0)] {
            let contrast = text.contrast(ground);
            prop_assert!(
                contrast >= least,
                "{text} on {ground} has {contrast}: {palette:?}"
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1_000))]

    #[test]
    fn text_is_readable_on_every_point_of_any_sky(
        theme in any_theme(),
        scheme in any_scheme(),
        position in 0.0_f32..=1.0,
    ) {
        assert_text_is_readable(&Palette::new(&theme, scheme), position)?;
    }

    #[test]
    fn colors_with_a_meaning_are_readable_on_surfaces_and_panels(
        theme in any_theme(),
        scheme in any_scheme(),
        position in 0.0_f32..=1.0,
    ) {
        let palette = Palette::new(&theme, scheme);
        let Signals { info, success, warning, danger } = palette.signals;
        let sky = palette.sky.color_at(position);
        for color in [palette.accent, info, success, warning, danger] {
            prop_assert!(color.contrast(palette.surface.over(sky)) >= 4.5);
            prop_assert!(color.contrast(palette.panel) >= 4.5);
            prop_assert!(color.contrast(palette.selected.over(sky)) >= 3.0);
        }
        prop_assert!(palette.on_accent.contrast(palette.accent) >= 4.5);
    }

    #[test]
    fn a_blend_is_exact_at_both_ends(
        from in any_theme(),
        to in any_theme(),
        from_scheme in any_scheme(),
        to_scheme in any_scheme(),
    ) {
        let (from, to) = (Palette::new(&from, from_scheme), Palette::new(&to, to_scheme));
        prop_assert_eq!(from.blend(&to, 0.0), from);
        prop_assert_eq!(from.blend(&to, 1.0), to);
        prop_assert_eq!(from.blend(&from, 0.4), from);
    }

    #[test]
    fn a_blend_never_jumps(
        from in any_theme(),
        to in any_theme(),
        from_scheme in any_scheme(),
        to_scheme in any_scheme(),
        t in 0.0_f32..=1.0,
    ) {
        let (from, to) = (Palette::new(&from, from_scheme), Palette::new(&to, to_scheme));
        let (before, after) = (from.blend(&to, t), from.blend(&to, t + 0.002));
        for (a, b) in opaque_colors(&before).into_iter().zip(opaque_colors(&after)) {
            let jump = Oklab::from(a).distance(b.into());
            // Eight bits per channel make steps of about 0.02 near black.
            prop_assert!(jump < 0.03, "{a} jumps to {b}");
        }
        for (a, b) in tints(&before).into_iter().zip(tints(&after)) {
            prop_assert!((a.alpha - b.alpha).abs() < 0.01);
        }
        let turn = (before.sky.angle - after.sky.angle).abs();
        prop_assert!(turn.min(360.0 - turn) < 1.0);
    }

    #[test]
    fn text_stays_readable_while_sliding_between_spaces_of_the_same_scheme(
        from in any_theme(),
        to in any_theme(),
        scheme in any_scheme(),
        t in 0.0_f32..=1.0,
        position in 0.0_f32..=1.0,
    ) {
        let palette = Palette::new(&from, scheme).blend(&Palette::new(&to, scheme), t);
        assert_text_is_readable(&palette, position)?;
    }
}

fn opaque_colors(palette: &Palette) -> Vec<Rgb> {
    let TextColors {
        primary,
        secondary,
        disabled,
    } = palette.text;
    let mut colors = vec![primary, secondary, disabled, palette.panel, palette.accent];
    colors.extend(palette.sky.stops);
    colors
}

fn tints(palette: &Palette) -> [Tint; 5] {
    [
        palette.surface,
        palette.hover,
        palette.pressed,
        palette.selected,
        palette.separator,
    ]
}

#[test]
fn a_theme_that_imposes_night_is_dark_even_by_day() {
    let night = SpaceTheme {
        appearance: Appearance::Dark,
        ..SpaceTheme::default()
    };
    assert_eq!(Palette::new(&night, Scheme::Light).scheme, Scheme::Dark);
}

#[test]
fn a_theme_without_opinion_follows_what_it_inherits() {
    let theme = SpaceTheme::default();
    for scheme in [Scheme::Light, Scheme::Dark] {
        assert_eq!(Palette::new(&theme, scheme).scheme, scheme);
    }
}

#[test]
fn more_intensity_brings_the_sky_closer_to_the_chosen_color() {
    let chosen = Rgb::hex(0x2b_7f_d1);
    let chroma = |intensity| {
        let theme = SpaceTheme {
            colors: vec![chosen],
            intensity,
            ..SpaceTheme::default()
        };
        let Oklab { a, b, .. } = Palette::new(&theme, Scheme::Dark).sky.stops[1].into();
        a.hypot(b)
    };
    assert!(chroma(0.0) < chroma(0.5) && chroma(0.5) < chroma(1.0));
}

#[test]
fn a_broken_theme_is_painted_like_the_default_one() {
    let broken = SpaceTheme {
        colors: Vec::new(),
        ..SpaceTheme::default()
    };
    let expected = Palette::new(&SpaceTheme::default(), Scheme::Dark);
    assert_eq!(Palette::new(&broken, Scheme::Dark), expected);
}

#[test]
fn less_important_text_stands_out_less() {
    for preset in &PRESETS {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let palette = Palette::new(&preset.theme(), scheme);
            let contrast = |text: Rgb| text.contrast(palette.sky.stops[1]);
            let TextColors {
                primary,
                secondary,
                disabled,
            } = palette.text;
            assert!(
                contrast(primary) > contrast(secondary) + 1.0
                    && contrast(secondary) > contrast(disabled) + 0.5,
                "{} in {scheme:?}: {palette:?}",
                preset.id
            );
        }
    }
}
