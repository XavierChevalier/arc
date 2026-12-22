use super::area::Area;
use super::planner::Planner;
use super::{Sheet, Sprite};
use crate::records::{Instance, Kind, luma, premultiplied};
use cosmic_text::{CacheKey, SubpixelBin};
use solstice_ui::scene::{Color, Glyph, GlyphRun, Icon, Rect};

/// Scale at which text and icons are drawn into the atlas, for a layer enlarged `scale` times.
///
/// Around one, the plain size is stretched: an entrance animation must not redraw every glyph at
/// every frame. Further away, coarse steps keep a zoomed board sharp.
fn raster_scale(scale: f32) -> f32 {
    const STEP: f32 = 0.25;
    if (scale - 1.0).abs() <= 0.12 {
        1.0
    } else if scale < 1.0 {
        ((scale / (STEP / 2.0)).round() * (STEP / 2.0)).max(STEP / 2.0)
    } else {
        ((scale / STEP).round() * STEP).min(8.0)
    }
}

/// Lands on the pixel grid when an animation has all but settled there.
fn settle(position: f32) -> f32 {
    let nearest = position.round();
    if (position - nearest).abs() < 0.05 {
        nearest
    } else {
        position
    }
}

/// Where sprites of the current layer go, relative to their place without layers.
struct Placement {
    scale: f32,
    offset: [f32; 2],
    raster: f32,
}

impl Placement {
    fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            x * self.scale + self.offset[0],
            y * self.scale + self.offset[1],
        ]
    }

    /// An instance showing `sprite` from a pen position in the current layer.
    fn instance(&self, sprite: &Sprite, pen: [f32; 2], color: Color, opacity: f32) -> Instance {
        let stretch = self.scale / self.raster;
        let [x, y] = self.point(pen);
        let x = settle(x + sprite.offset[0] as f32 * stretch);
        let y = settle(y + sprite.offset[1] as f32 * stretch);
        let [width, height] = sprite.size.map(|side| side as f32 * stretch);
        // Between two pixels, smoothing spills half a texel over the edge.
        let aligned = x.fract() == 0.0 && y.fract() == 0.0 && (stretch - 1.0).abs() < 1e-4;
        let spill = if aligned { 0.0 } else { stretch / 2.0 };
        let bounds = Area::around(&Rect::new(x, y, width, height).inset(-spill));
        let kind = match sprite.sheet {
            Sheet::Mask => Kind::Mask,
            Sheet::Emoji => Kind::Emoji,
        };
        let mut instance = Instance::new(kind, bounds.0);
        instance.shape = [x, y, width, height];
        instance.radii = [
            sprite.texel[0] as f32,
            sprite.texel[1] as f32,
            1.0 / stretch,
            0.0,
        ];
        instance.fill = premultiplied(color.alpha(opacity));
        instance.extra = [luma(color), color.a * opacity, 0.0, 0.0];
        instance
    }
}

impl Planner<'_> {
    fn placement(&self) -> Placement {
        let scale = self.transform.scale / self.device_scale;
        Placement {
            scale,
            offset: self.transform.offset,
            raster: raster_scale(scale),
        }
    }

    pub(super) fn text(&mut self, run: &GlyphRun) {
        if run.color.a <= 0.0 {
            return;
        }
        let placement = self.placement();
        for glyph in run.glyphs.iter() {
            let (key, pen) = resize(glyph, placement.raster);
            if let Some(sprite) = self.assets.glyph(key) {
                let instance = placement.instance(&sprite, pen, run.color, self.opacity);
                self.push(instance, None);
            }
        }
    }

    pub(super) fn icon(&mut self, icon: &Icon) {
        if icon.color.a <= 0.0 {
            return;
        }
        let placement = self.placement();
        let pixels = |logical: f32| logical * self.device_scale;
        let size = [icon.rect.width, icon.rect.height]
            .map(|side| (pixels(side) * placement.raster).round().max(0.0) as u32);
        if size.contains(&0) {
            return;
        }
        if let Some(sprite) = self.assets.icon(icon.name, size) {
            // Icons rest on whole pixels, like glyphs, whatever the layout says.
            let [x, y] = icon.rect.center().map(pixels);
            let corner = [
                (x - size[0] as f32 / placement.raster / 2.0).round(),
                (y - size[1] as f32 / placement.raster / 2.0).round(),
            ];
            let instance = placement.instance(&sprite, corner, icon.color, self.opacity);
            self.push(instance, None);
        }
    }
}

/// The glyph to rasterise at another scale, and its pen position before any layer.
fn resize(glyph: &Glyph, raster: f32) -> (CacheKey, [f32; 2]) {
    let pen = [glyph.x as f32, glyph.y as f32];
    if (raster - 1.0).abs() < f32::EPSILON {
        return (glyph.key, pen);
    }
    let key = CacheKey {
        font_size_bits: (f32::from_bits(glyph.key.font_size_bits) * raster).to_bits(),
        x_bin: SubpixelBin::Zero,
        y_bin: SubpixelBin::Zero,
        ..glyph.key
    };
    let exact = [
        pen[0] + glyph.key.x_bin.as_float(),
        pen[1] + glyph.key.y_bin.as_float(),
    ];
    (key, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_popup_growing_into_place_keeps_its_glyphs() {
        assert!((raster_scale(0.94) - 1.0).abs() < f32::EPSILON);
        assert!((raster_scale(1.03) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_board_zoomed_twice_is_drawn_twice_as_large() {
        assert!((raster_scale(2.0) - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_settled_position_is_exactly_on_the_grid() {
        assert!((settle(12.03) - 12.0).abs() < f32::EPSILON);
        assert!((settle(12.3) - 12.3).abs() < f32::EPSILON);
    }

    proptest! {
        #[test]
        fn glyphs_are_never_stretched_much(scale in 0.2_f32..8.0) {
            let stretch = scale / raster_scale(scale);
            prop_assert!((0.7..=1.5).contains(&stretch));
        }
    }
}
