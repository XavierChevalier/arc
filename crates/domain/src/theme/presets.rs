//! Ready-made skies, from before dawn to deep night.

use super::{Appearance, Rgb, SpaceTheme};

/// A sky with a name. `id` is the key of its label in the text catalogue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    /// From the top of the sky down to the horizon.
    pub colors: &'static [Rgb],
    pub angle: f32,
    pub intensity: f32,
    pub grain: f32,
    pub appearance: Appearance,
}

impl Preset {
    pub fn theme(&self) -> SpaceTheme {
        SpaceTheme {
            colors: self.colors.to_vec(),
            angle: self.angle,
            intensity: self.intensity,
            grain: self.grain,
            appearance: self.appearance,
        }
    }

    /// The preset a theme was taken from, if it was not changed since.
    pub fn matching(theme: &SpaceTheme) -> Option<&'static Self> {
        PRESETS.iter().find(|preset| preset.theme() == *theme)
    }
}

const fn sky(id: &'static str, colors: &'static [Rgb], angle: f32, intensity: f32) -> Preset {
    Preset {
        id,
        colors,
        angle,
        intensity,
        grain: 0.12,
        appearance: Appearance::Auto,
    }
}

const fn night(id: &'static str, colors: &'static [Rgb], angle: f32, intensity: f32) -> Preset {
    Preset {
        appearance: Appearance::Dark,
        ..sky(id, colors, angle, intensity)
    }
}

/// In the order of a day. The first one is the theme of a new space.
pub const PRESETS: [Preset; 11] = [
    sky(
        "first-light",
        &[
            Rgb::hex(0x4a_5a_a8),
            Rgb::hex(0xd9_86_a6),
            Rgb::hex(0xff_c2_7a),
        ],
        168.0,
        0.6,
    ),
    sky(
        "valley-mist",
        &[Rgb::hex(0x9f_bc_c9), Rgb::hex(0xe6_d9_c6)],
        180.0,
        0.45,
    ),
    sky(
        "clear-noon",
        &[Rgb::hex(0x2b_7f_d1), Rgb::hex(0x86_cc_ec)],
        180.0,
        0.65,
    ),
    sky("passing-cloud", &[Rgb::hex(0x7d_8c_9e)], 200.0, 0.4),
    sky(
        "after-rain",
        &[
            Rgb::hex(0x4b_7b_94),
            Rgb::hex(0x4f_b0_9a),
            Rgb::hex(0xd8_dc_8a),
        ],
        150.0,
        0.55,
    ),
    sky(
        "ripe-field",
        &[Rgb::hex(0xe2_a4_35), Rgb::hex(0xc9_cf_6b)],
        195.0,
        0.55,
    ),
    sky(
        "low-sun",
        &[
            Rgb::hex(0x8d_52_a3),
            Rgb::hex(0xf0_72_5c),
            Rgb::hex(0xff_b8_5e),
        ],
        160.0,
        0.7,
    ),
    sky(
        "last-ember",
        &[Rgb::hex(0x5a_2b_66), Rgb::hex(0xe2_56_46)],
        185.0,
        0.75,
    ),
    sky(
        "slow-dusk",
        &[Rgb::hex(0x35_4b_a8), Rgb::hex(0x8a_78_d8)],
        175.0,
        0.6,
    ),
    night(
        "polar-glow",
        &[
            Rgb::hex(0x1c_3f_70),
            Rgb::hex(0x24_90_80),
            Rgb::hex(0x7b_5c_cf),
        ],
        140.0,
        0.7,
    ),
    night(
        "moonless",
        &[Rgb::hex(0x16_17_2b), Rgb::hex(0x34_37_6e)],
        180.0,
        0.8,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_preset_is_a_valid_theme_with_its_own_name() {
        let names: BTreeSet<_> = PRESETS.iter().map(|preset| preset.id).collect();
        assert_eq!(names.len(), PRESETS.len());
        for preset in &PRESETS {
            assert_eq!(preset.theme().validate(), Ok(()), "{}", preset.id);
        }
    }

    #[test]
    fn a_theme_is_recognised_until_it_is_changed() {
        let mut theme = PRESETS[2].theme();
        assert_eq!(Preset::matching(&theme), Some(&PRESETS[2]));
        theme.intensity = 0.1;
        assert_eq!(Preset::matching(&theme), None);
    }
}
