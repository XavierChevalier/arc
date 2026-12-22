//! The built-in icon set, embedded at compile time from `assets/icons`.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// Names of the built-in icons, sorted.
pub fn icon_names() -> impl Iterator<Item = &'static str> {
    ICONS.iter().map(|(name, _)| *name)
}

/// Coverage of an icon at a size in physical pixels, stretched if the proportions differ.
/// `None` when the icon does not exist.
pub(crate) fn mask(name: &str, size: [u32; 2]) -> Option<Vec<u8>> {
    let index = ICONS.binary_search_by_key(&name, |(name, _)| name).ok()?;
    let options = usvg::Options::default();
    let tree = usvg::Tree::from_data(ICONS[index].1, &options, &usvg::Resolvers::default()).ok()?;
    let mut pixmap = Pixmap::new(size[0], size[1])?;
    let scale = Transform::from_scale(
        size[0] as f32 / tree.size().width(),
        size[1] as f32 / tree.size().height(),
    );
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    Some(pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_something_and_stays_off_the_edge() {
        for name in icon_names() {
            let side = 40;
            let mask = mask(name, [side, side]).unwrap();
            let inked = mask.iter().filter(|&&alpha| alpha > 128).count();
            assert!(inked > 20, "{name} is almost empty");
            let last = side as usize - 1;
            let on_edge = mask.iter().enumerate().any(|(index, &alpha)| {
                let (x, y) = (index % side as usize, index / side as usize);
                alpha > 0 && (x == 0 || y == 0 || x == last || y == last)
            });
            assert!(!on_edge, "{name} is cut by its frame");
        }
    }

    #[test]
    fn icons_follow_the_grid_and_the_stroke_of_the_set() {
        for (name, svg) in ICONS {
            let svg = std::str::from_utf8(svg).unwrap();
            assert!(svg.contains(r#"viewBox="0 0 20 20""#), "{name}: grid");
            assert!(svg.contains(r#"stroke-width="1.6""#), "{name}: stroke");
        }
    }

    #[test]
    fn an_unknown_icon_is_nothing() {
        assert_eq!(mask("no-such-icon", [20, 20]), None);
    }
}
