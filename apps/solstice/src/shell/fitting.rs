//! Pages whose picture has not the size of their place yet: Chromium needs a moment to paint again.

use solstice_ui::scene::{Color, Command, Corners, Fill, Picture, Quad, Rect};
use std::collections::HashMap;

/// Looked at on each side of a page to know its background.
const PLACES: usize = 24;
/// From the sides of a page to where it is looked at, past a scrollbar.
const INSET: usize = 24;

/// What a page looked like the last time it was painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    /// In physical pixels.
    width: u32,
    height: u32,
    /// The colour behind its content.
    ground: Color,
}

impl Sight {
    /// `pixels` are those of Chromium: blue, green, red, opacity.
    pub(super) fn of(pixels: &[u8], width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            ground: ground(pixels, width as usize, height as usize).unwrap_or(Color::WHITE),
        }
    }

    /// The page at its own size on its own ground, rather than squeezed or stretched into its
    /// place. `None` when it fits.
    pub(super) fn fitted(&self, page: &Picture, scale: f32) -> Option<[Command; 2]> {
        let own = [self.width as f32 / scale, self.height as f32 / scale];
        let place = page.rect;
        let fits = |own: f32, given: f32| (own - given).abs() < 1.0;
        if fits(own[0], place.width) && fits(own[1], place.height) || self.is_rescaled(page, scale)
        {
            return None;
        }
        let shown = [own[0].min(place.width), own[1].min(place.height)];
        let (is_wide, is_high) = (own[0] >= place.width, own[1] >= place.height);
        let [top_left, top_right, bottom_right, bottom_left] = page.corners.0;
        let reached = |corner: f32, is_reached: bool| if is_reached { corner } else { 0.0 };
        let ground = Quad {
            rect: place,
            corners: page.corners,
            fill: Fill::Solid(self.ground.alpha(page.opacity)),
            border: None,
            shadow: None,
        };
        let picture = Picture {
            rect: Rect::new(place.x, place.y, shown[0], shown[1]),
            source: Rect::new(0.0, 0.0, shown[0] / own[0], shown[1] / own[1]),
            corners: Corners([
                top_left,
                reached(top_right, is_wide),
                reached(bottom_right, is_wide && is_high),
                reached(bottom_left, is_high),
            ]),
            ..page.clone()
        };
        Some([Command::Quad(ground), Command::Picture(picture)])
    }

    /// Whether the window went to a screen with smaller or larger pixels: the page itself is the
    /// same, and can be scaled until it is painted again.
    fn is_rescaled(&self, page: &Picture, scale: f32) -> bool {
        let across = page.rect.width * scale / self.width as f32;
        let down = page.rect.height * scale / self.height as f32;
        (across / down - 1.0).abs() < 0.01 && (across - 1.0).abs() > 0.1
    }
}

/// The colour found most often along the sides.
fn ground(pixels: &[u8], width: usize, height: usize) -> Option<Color> {
    let at = |x: usize, y: usize| {
        let first = (y * width + x) * 4;
        let pixel = pixels.get(first..first + 4)?;
        Some([pixel[2], pixel[1], pixel[0]])
    };
    let sides = [INSET.min(width / 2), width.saturating_sub(INSET + 1)];
    let mut found: HashMap<[u8; 3], usize> = HashMap::new();
    for place in 0..PLACES {
        let y = place * height / PLACES;
        for color in sides.iter().filter_map(|x| at(*x, y)) {
            *found.entry(color).or_default() += 1;
        }
    }
    let ([r, g, b], _) = found
        .into_iter()
        .max_by_key(|(color, times)| (*times, *color))?;
    Some(Color::from_bytes(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_ui::scene::TextureId;

    const NAVY: [u8; 4] = [90, 20, 10, 255];
    const SNOW: [u8; 4] = [250, 250, 250, 255];

    /// A white page with a scrollbar and a line of another colour.
    fn page(width: u32, height: u32) -> Vec<u8> {
        let pixels = (0..width * height).map(|index| {
            let (x, y) = (index % width, index / width);
            let is_other = x + 15 >= width || y == height / 2;
            if is_other { NAVY } else { SNOW }
        });
        pixels.flatten().collect()
    }

    fn sight(width: u32, height: u32) -> Sight {
        Sight::of(&page(width, height), width, height)
    }

    fn placed(width: f32, height: f32) -> Picture {
        Picture {
            texture: TextureId::Page(1),
            rect: Rect::new(100.0, 10.0, width, height),
            source: Rect::UNIT,
            corners: Corners::default(),
            opacity: 0.5,
        }
    }

    fn drawn(sight: Sight, page: &Picture, scale: f32) -> (Color, Rect, Rect) {
        let Some([Command::Quad(ground), Command::Picture(picture)]) = sight.fitted(page, scale)
        else {
            panic!("not fitted");
        };
        assert_eq!((ground.rect, picture.opacity), (page.rect, page.opacity));
        let Fill::Solid(color) = ground.fill else {
            panic!("{:?}", ground.fill);
        };
        (color, picture.rect, picture.source)
    }

    #[test]
    fn a_page_of_the_size_of_its_place_is_drawn_as_it_is() {
        assert_eq!(sight(300, 200).fitted(&placed(300.0, 200.0), 1.0), None);
        // Physical pixels are whole, places are not.
        assert_eq!(sight(451, 300).fitted(&placed(300.3, 200.0), 1.5), None);
    }

    #[test]
    fn a_page_given_more_room_is_not_stretched() {
        let (ground, picture, source) = drawn(sight(300, 200), &placed(500.0, 200.0), 1.0);
        assert_eq!(picture, Rect::new(100.0, 10.0, 300.0, 200.0));
        assert_eq!(source, Rect::UNIT);
        assert_eq!(ground, Color::from_bytes(250, 250, 250).alpha(0.5));
    }

    #[test]
    fn a_page_given_less_room_is_cut_and_not_squeezed() {
        let (_, picture, source) = drawn(sight(600, 400), &placed(150.0, 200.0), 2.0);
        assert_eq!(picture, Rect::new(100.0, 10.0, 150.0, 200.0));
        assert_eq!(source, Rect::new(0.0, 0.0, 0.5, 1.0));
    }

    #[test]
    fn a_page_that_comes_from_another_screen_is_scaled_until_it_is_painted_again() {
        let place = placed(500.5, 400.0);
        assert_eq!(sight(1_001, 800).fitted(&place, 1.0), None);
        assert_eq!(sight(501, 400).fitted(&place, 1.5), None);
        assert!(sight(501, 200).fitted(&place, 1.5).is_some());
    }

    #[test]
    fn a_page_is_rounded_only_where_it_reaches_the_corners_of_its_place() {
        let corners = |own: [u32; 2]| {
            let place = Picture {
                corners: Corners::all(8.0),
                ..placed(300.0, 200.0)
            };
            let [_, Command::Picture(picture)] = sight(own[0], own[1]).fitted(&place, 1.0)? else {
                return None;
            };
            Some(picture.corners.0)
        };
        assert_eq!(corners([200, 200]), Some([8.0, 0.0, 0.0, 8.0]));
        assert_eq!(corners([300, 100]), Some([8.0, 8.0, 0.0, 0.0]));
        assert_eq!(corners([400, 200]), Some([8.0; 4]));
    }

    #[test]
    fn a_page_smaller_than_a_scrollbar_has_a_ground_too() {
        assert_eq!(Sight::of(&NAVY, 1, 1).ground, Color::from_bytes(10, 20, 90));
        assert_eq!(Sight::of(&[], 0, 0).ground, Color::WHITE);
    }
}
