/// Straight-alpha sRGB colour, components from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    /// From a literal such as `0xff8a5c`.
    pub fn hex(value: u32) -> Self {
        let [_, r, g, b] = value.to_be_bytes();
        Self::from_bytes(r, g, b)
    }

    pub fn from_bytes(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: 1.0,
        }
    }

    /// Multiplies the current alpha.
    #[must_use]
    pub fn alpha(self, alpha: f32) -> Self {
        Self {
            a: self.a * alpha,
            ..self
        }
    }

    /// Component-wise interpolation; `t` is clamped to 0..=1.
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Self {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
            a: lerp(self.a, other.a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_reaches_both_ends_and_never_overshoots() {
        let (from, to) = (Color::BLACK, Color::WHITE);
        assert_eq!(from.mix(to, -1.0), from);
        assert_eq!(from.mix(to, 2.0), to);
    }

    #[test]
    fn alpha_compounds() {
        assert!((Color::WHITE.alpha(0.5).alpha(0.5).a - 0.25).abs() < f32::EPSILON);
    }
}
