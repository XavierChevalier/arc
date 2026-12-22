use solstice_ui::scene::{Corners, Layer, Rect};

/// Scale, then translation: from the coordinates of a command to physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transform {
    pub scale: f32,
    pub offset: [f32; 2],
}

impl Transform {
    pub(crate) fn scaling(scale: f32) -> Self {
        Self {
            scale,
            offset: [0.0; 2],
        }
    }

    /// The transform of the content of `layer`, itself placed by `self`.
    pub(crate) fn enter(&self, layer: &Layer) -> Self {
        let shift = |axis: usize| layer.origin[axis] * (1.0 - layer.scale) + layer.offset[axis];
        Self {
            scale: self.scale * layer.scale,
            offset: self.point([shift(0), shift(1)]),
        }
    }

    pub(crate) fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            x * self.scale + self.offset[0],
            y * self.scale + self.offset[1],
        ]
    }

    pub(crate) fn rect(&self, rect: &Rect) -> Rect {
        let [x, y] = self.point([rect.x, rect.y]);
        Rect::new(x, y, rect.width * self.scale, rect.height * self.scale)
    }

    /// Radii in pixels, reduced together when two of them do not fit on a side.
    pub(crate) fn corners(&self, corners: Corners, rect: &Rect) -> [f32; 4] {
        let radii = corners.0.map(|radius| (radius * self.scale).max(0.0));
        let [top_left, top_right, bottom_right, bottom_left] = radii;
        let fit = [
            (rect.width, top_left + top_right),
            (rect.width, bottom_left + bottom_right),
            (rect.height, top_left + bottom_left),
            (rect.height, top_right + bottom_right),
        ]
        .into_iter()
        .filter(|(_, sum)| *sum > 0.0)
        .map(|(side, sum)| side / sum)
        .fold(1.0, f32::min);
        radii.map(|radius| radius * fit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: [f32; 2], right: [f32; 2]) -> bool {
        (left[0] - right[0]).abs() < 1e-3 && (left[1] - right[1]).abs() < 1e-3
    }

    #[test]
    fn scaling_a_layer_leaves_its_origin_in_place() {
        let layer = Layer {
            scale: 0.5,
            origin: [40.0, 20.0],
            ..Layer::default()
        };
        let inner = Transform::scaling(2.0).enter(&layer);
        assert!(close(inner.point([40.0, 20.0]), [80.0, 40.0]));
        assert!(close(inner.point([0.0, 0.0]), [40.0, 20.0]));
    }

    #[test]
    fn the_offset_of_a_layer_is_not_scaled_by_it() {
        let layer = Layer {
            scale: 3.0,
            offset: [5.0, 0.0],
            ..Layer::default()
        };
        let inner = Transform::scaling(2.0).enter(&layer);
        assert!(close(inner.point([0.0, 0.0]), [10.0, 0.0]));
    }

    #[test]
    fn nested_layers_compose_from_the_outside_in() {
        let grow = Layer {
            scale: 2.0,
            ..Layer::default()
        };
        let shift = Layer {
            offset: [3.0, 4.0],
            ..Layer::default()
        };
        let inner = Transform::scaling(1.0).enter(&grow).enter(&shift);
        assert!(close(inner.point([1.0, 1.0]), [8.0, 10.0]));
    }

    #[test]
    fn radii_that_do_not_fit_shrink_together() {
        let rect = Rect::new(0.0, 0.0, 20.0, 100.0);
        let corners = Corners([30.0, 10.0, 0.0, 0.0]);
        let [top_left, top_right, ..] = Transform::scaling(1.0).corners(corners, &rect);
        assert!((top_left - 15.0).abs() < 1e-3 && (top_right - 5.0).abs() < 1e-3);
    }
}
