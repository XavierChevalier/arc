use super::area::Area;
use super::planner::Planner;
use crate::records::{Instance, Kind};
use solstice_ui::scene::{Picture, Rect};

/// How the texture is laid under the pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mapping {
    /// Texture coordinates at pixel zero, then per pixel.
    uv: [f32; 4],
    /// Texture coordinates that may be read.
    limits: [f32; 4],
    /// Level of detail: 0 at full size, 1 at half size, and so on.
    detail: f32,
}

impl Mapping {
    fn new(texture: [u32; 2], source: &Rect, target: &Rect) -> Self {
        let [width, height] = texture.map(|side| side as f32);
        let first = [source.x * width, source.y * height];
        let shown = [source.width * width, source.height * height];
        let place = [target.x, target.y];
        let sides = [target.width, target.height];
        let is_exact = |axis: usize| (sides[axis] - shown[axis]).abs() < 1.0;
        // Fractional scales give a card a hair more or less than the page it shows. Stretching
        // the page by that hair would blur all of its text: lay it texel on pixel instead.
        let (place, step) = if is_exact(0) && is_exact(1) {
            (place.map(f32::round), [1.0; 2])
        } else {
            (place, [shown[0] / sides[0], shown[1] / sides[1]])
        };
        Self {
            uv: [
                (first[0] - place[0] * step[0]) / width,
                (first[1] - place[1] * step[1]) / height,
                step[0] / width,
                step[1] / height,
            ],
            limits: [
                (first[0] + 0.5) / width,
                (first[1] + 0.5) / height,
                ((first[0] + shown[0]).min(width) - 0.5) / width,
                ((first[1] + shown[1]).min(height) - 0.5) / height,
            ],
            detail: step[0].max(step[1]).log2().max(0.0),
        }
    }
}

impl Planner<'_> {
    pub(super) fn picture(&mut self, picture: &Picture) {
        let rect = self.transform.rect(&picture.rect);
        let opacity = picture.opacity.clamp(0.0, 1.0) * self.opacity;
        let source = picture.source;
        let seen = source.intersect(&Rect::UNIT);
        let sides = [rect.width, rect.height, seen.width, seen.height];
        if opacity <= 0.0 || sides.iter().any(|side| *side <= 0.0) {
            return;
        }
        let Some(texture) = self.assets.picture(picture.texture) else {
            return;
        };
        // Nothing can be told of what would be on the left of a texture, nor above it.
        let source = Rect::new(
            seen.x,
            seen.y,
            source.right() - seen.x,
            source.bottom() - seen.y,
        );
        let mapping = Mapping::new(texture, &source, &rect);
        // The shader averages four taps, enough for a reduction by two.
        if mapping.detail > 1.0 && !self.plan.reduced.contains(&picture.texture) {
            self.plan.reduced.push(picture.texture);
        }
        let mut instance = Instance::new(Kind::Picture, Area::around(&rect).0);
        let [x, y] = rect.center();
        instance.shape = [x, y, rect.width / 2.0, rect.height / 2.0];
        instance.radii = self.transform.corners(picture.corners, &rect);
        instance.fill = mapping.uv;
        instance.border = mapping.limits;
        instance.extra = [opacity, mapping.detail, 0.0, 0.0];
        self.push(instance, Some(picture.texture));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texel_at(mapping: &Mapping, texture: [u32; 2], pixel: [f32; 2]) -> [f32; 2] {
        [0, 1].map(|axis| {
            (mapping.uv[axis] + pixel[axis] * mapping.uv[axis + 2]) * texture[axis] as f32
        })
    }

    #[test]
    fn a_page_shown_at_its_size_falls_texel_on_pixel_at_fractional_scales() {
        let target = Rect::new(310.4, 10.0, 1253.75, 700.2);
        let mapping = Mapping::new([1254, 700], &Rect::UNIT, &target);
        let [x, y] = texel_at(&mapping, [1254, 700], [410.5, 20.5]);
        assert!((x - 100.5).abs() < 1e-2 && (y - 10.5).abs() < 1e-2);
        assert!(mapping.detail.abs() < f32::EPSILON);
    }

    #[test]
    fn a_thumbnail_asks_for_the_matching_level_of_detail() {
        let target = Rect::new(0.0, 0.0, 100.0, 100.0);
        let mapping = Mapping::new([800, 400], &Rect::UNIT, &target);
        assert!((mapping.detail - 3.0).abs() < 1e-4);
    }

    #[test]
    fn a_part_of_the_texture_fills_the_target() {
        let target = Rect::new(10.0, 10.0, 50.0, 50.0);
        let source = Rect::new(0.5, 0.0, 0.5, 1.0);
        let mapping = Mapping::new([200, 200], &source, &target);
        let [left, _] = texel_at(&mapping, [200, 200], [10.0, 10.0]);
        let [right, bottom] = texel_at(&mapping, [200, 200], [60.0, 60.0]);
        assert!((left - 100.0).abs() < 1e-3);
        assert!((right - 200.0).abs() < 1e-3 && (bottom - 200.0).abs() < 1e-3);
    }
}
