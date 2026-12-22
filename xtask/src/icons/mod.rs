//! The icon of the application, in the shapes each system wants. Everything comes from one
//! drawing, so none of it is kept in the repository.

mod icns;
mod ico;

use crate::failure::{Failure, Result};
use crate::tree::Tree;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

const DRAWING: &[u8] = include_bytes!("../../../assets/brand/app-icon.svg");
/// Sides of the pictures desktops look for, in pixels.
pub(crate) const SIDES: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];

#[derive(Debug)]
pub(crate) struct Icon {
    drawing: usvg::Tree,
}

impl Icon {
    pub(crate) fn of_the_brand() -> Result<Self> {
        let drawing = usvg::Tree::from_data(
            DRAWING,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .map_err(|error| Failure::Drawing(error.to_string()))?;
        Ok(Self { drawing })
    }

    pub(crate) fn svg() -> &'static [u8] {
        DRAWING
    }

    fn draw(&self, side: u32) -> Result<Pixmap> {
        let mut canvas = Pixmap::new(side, side)
            .ok_or_else(|| Failure::Drawing(format!("{side} pixels is not a size")))?;
        let size = self.drawing.size();
        let scale = side as f32 / size.width().max(size.height());
        resvg::render(
            &self.drawing,
            Transform::from_scale(scale, scale),
            &mut canvas.as_mut(),
        );
        Ok(canvas)
    }

    pub(crate) fn png(&self, side: u32) -> Result<Vec<u8>> {
        self.draw(side)?
            .encode_png()
            .map_err(|error| Failure::Drawing(error.to_string()))
    }

    /// Red, green, blue and alpha of each pixel, colours not multiplied by alpha.
    fn pixels(&self, side: u32) -> Result<Vec<[u8; 4]>> {
        let canvas = self.draw(side)?;
        let straight = canvas.pixels().iter().map(|pixel| {
            let colour = pixel.demultiply();
            [colour.red(), colour.green(), colour.blue(), colour.alpha()]
        });
        Ok(straight.collect())
    }

    /// The icon of macOS applications.
    pub(crate) fn icns(&self) -> Result<Vec<u8>> {
        icns::encode(self)
    }

    /// The icon of Windows, and of the web.
    fn ico(&self) -> Result<Vec<u8>> {
        ico::encode(self)
    }

    /// Every shape, for whoever needs one by hand.
    pub(crate) fn every_shape(&self, name: &str) -> Result<Tree> {
        let mut tree = Tree::default();
        for side in SIDES.into_iter().chain([1024]) {
            tree.bytes(format!("{name}-{side}.png"), self.png(side)?);
        }
        tree.bytes(format!("{name}.icns"), self.icns()?);
        tree.bytes(format!("{name}.ico"), self.ico()?);
        tree.bytes(format!("{name}.svg"), DRAWING);
        Ok(tree)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_have_the_side_they_were_asked() {
        let icon = Icon::of_the_brand().unwrap();
        for side in SIDES {
            let picture = image::load_from_memory(&icon.png(side).unwrap()).unwrap();
            assert_eq!((picture.width(), picture.height()), (side, side));
        }
    }

    #[test]
    fn the_shape_is_drawn_in_the_middle_of_nothing() {
        let icon = Icon::of_the_brand().unwrap();
        let pixels = icon.pixels(64).unwrap();
        assert_eq!(pixels[0][3], 0, "corners are transparent");
        assert_eq!(pixels[32 * 64 + 32][3], 255, "the centre is opaque");
    }

    #[test]
    fn colours_do_not_darken_where_the_shape_fades() {
        let icon = Icon::of_the_brand().unwrap();
        // The lower edge of the shape is Ember on transparent, half covered by the last pixels.
        let faded = icon.pixels(16).unwrap();
        let edge = faded.iter().rev().find(|pixel| pixel[3] > 0).unwrap();
        assert!(edge[3] < 255 && edge[0] > 200, "{edge:?}");
    }

    #[test]
    fn a_size_of_nothing_is_an_error() {
        assert!(Icon::of_the_brand().unwrap().png(0).is_err());
    }
}
