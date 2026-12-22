use solstice_ui::scene::Rect;

/// Whole physical pixels: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Area(pub [f32; 4]);

impl Area {
    pub(crate) const EMPTY: Self = Self([0.0; 4]);

    /// Every pixel touched by `rect`.
    pub(crate) fn around(rect: &Rect) -> Self {
        // Positions carry rounding noise from the transforms: a hair past a pixel edge is not
        // worth a row of invisible pixels.
        const NOISE: f32 = 1e-3;
        Self([
            (rect.x + NOISE).floor(),
            (rect.y + NOISE).floor(),
            (rect.right() - NOISE).ceil(),
            (rect.bottom() - NOISE).ceil(),
        ])
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0[2] <= self.0[0] || self.0[3] <= self.0[1]
    }

    #[must_use]
    pub(crate) fn intersect(&self, other: Self) -> Self {
        let [left, top, right, bottom] = self.0;
        let common = Self([
            left.max(other.0[0]),
            top.max(other.0[1]),
            right.min(other.0[2]),
            bottom.min(other.0[3]),
        ]);
        if common.is_empty() {
            Self::EMPTY
        } else {
            common
        }
    }

    /// The smallest area holding both.
    #[must_use]
    pub(crate) fn union(&self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return *self;
        }
        let [left, top, right, bottom] = self.0;
        Self([
            left.min(other.0[0]),
            top.min(other.0[1]),
            right.max(other.0[2]),
            bottom.max(other.0[3]),
        ])
    }

    #[must_use]
    pub(crate) fn outset(&self, by: f32) -> Self {
        let [left, top, right, bottom] = self.0;
        Self([left - by, top - by, right + by, bottom + by])
    }

    /// The same area at half the resolution, `depth` times.
    #[must_use]
    pub(crate) fn reduced(&self, depth: u32) -> Self {
        let factor = 0.5_f32.powi(depth.cast_signed());
        let [left, top, right, bottom] = self.0;
        Self([
            (left * factor).floor(),
            (top * factor).floor(),
            (right * factor).ceil(),
            (bottom * factor).ceil(),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fractional_rectangle_covers_the_pixels_it_touches() {
        let area = Area::around(&Rect::new(1.5, 2.0, 2.0, 3.0));
        assert_eq!(area, Area([1.0, 2.0, 4.0, 5.0]));
    }

    #[test]
    fn rounding_noise_does_not_add_a_pixel() {
        let area = Area::around(&Rect::new(1.000_01, 1.999_99, 2.0, 2.000_1));
        assert_eq!(area, Area([1.0, 2.0, 3.0, 4.0]));
    }

    #[test]
    fn areas_apart_share_nothing() {
        let shared = Area([0.0, 0.0, 4.0, 4.0]).intersect(Area([5.0, 0.0, 9.0, 4.0]));
        assert!(shared.is_empty());
    }

    #[test]
    fn an_empty_area_does_not_stretch_a_union() {
        let area = Area([5.0, 5.0, 9.0, 9.0]);
        assert_eq!(area.union(Area::EMPTY), area);
        assert_eq!(Area::EMPTY.union(area), area);
    }
}
