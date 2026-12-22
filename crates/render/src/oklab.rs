//! Conversion of gradient stops to `OKLab`, where a straight line looks like an even change.

use solstice_ui::scene::Color;

fn decode(encoded: f32) -> f32 {
    if encoded <= 0.04045 {
        encoded / 12.92
    } else {
        ((encoded + 0.055) / 1.055).powf(2.4)
    }
}

/// `OKLab` components premultiplied by alpha, so that a fade to transparent keeps its hue.
pub(crate) fn premultiplied(color: Color) -> [f32; 4] {
    let light = [color.r, color.g, color.b].map(decode);
    let cones = [
        mix([0.412_221_46, 0.536_332_55, 0.051_445_995], light).cbrt(),
        mix([0.211_903_5, 0.680_699_5, 0.107_396_96], light).cbrt(),
        mix([0.088_302_46, 0.281_718_85, 0.629_978_7], light).cbrt(),
    ];
    let lightness = mix([0.210_454_26, 0.793_617_8, -0.004_072_047], cones);
    let green_red = mix([1.977_998_5, -2.428_592_2, 0.450_593_7], cones);
    let blue_yellow = mix([0.025_904_037, 0.782_771_77, -0.808_675_77], cones);
    let weighed = [lightness, green_red, blue_yellow].map(|axis| axis * color.a);
    [weighed[0], weighed[1], weighed[2], color.a]
}

fn mix(shares: [f32; 3], of: [f32; 3]) -> f32 {
    shares
        .iter()
        .zip(of)
        .map(|(share, part)| share * part)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_has_full_lightness_and_no_hue() {
        let [lightness, green_red, blue_yellow, alpha] = premultiplied(Color::WHITE);
        assert!((lightness - 1.0).abs() < 1e-3);
        assert!(green_red.abs() < 1e-3 && blue_yellow.abs() < 1e-3);
        assert!((alpha - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_transparent_colour_weighs_nothing() {
        let faded = premultiplied(Color::hex(0xff_8a5c).alpha(0.0));
        assert!(faded.iter().all(|component| component.abs() < 1e-6));
    }

    #[test]
    fn warm_and_cold_colours_fall_on_opposite_sides() {
        let warm = premultiplied(Color::hex(0xff_c27a));
        let cold = premultiplied(Color::hex(0x6c_5ce0));
        assert!(warm[2] > 0.0 && cold[2] < 0.0);
    }
}
