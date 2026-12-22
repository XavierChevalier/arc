use crate::geometry::{Point, Rect, Size};

/// The part of an endless board that is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// The point of the board at the top left of the view.
    pub origin: Point,
    /// Pixels per board unit.
    pub zoom: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            origin: Point::new(0.0, 0.0),
            zoom: 1.0,
        }
    }
}

impl Viewport {
    pub const MIN_ZOOM: f32 = 0.1;
    pub const MAX_ZOOM: f32 = 8.0;

    pub fn to_board(self, screen: Point) -> Point {
        Point::new(
            self.origin.x + screen.x / self.zoom,
            self.origin.y + screen.y / self.zoom,
        )
    }

    pub fn to_screen(self, board: Point) -> Point {
        Point::new(
            (board.x - self.origin.x) * self.zoom,
            (board.y - self.origin.y) * self.zoom,
        )
    }

    pub fn rect_to_screen(self, board: Rect) -> Rect {
        let corner = self.to_screen(Point::new(board.x, board.y));
        Rect::new(
            corner.x,
            corner.y,
            board.width * self.zoom,
            board.height * self.zoom,
        )
    }

    /// What can be seen of the board in a view of this size: the rest needs no painting.
    pub fn visible(self, view: Size) -> Rect {
        Rect::new(
            self.origin.x,
            self.origin.y,
            view.width / self.zoom,
            view.height / self.zoom,
        )
    }

    /// Drags the board by a distance in pixels.
    #[must_use]
    pub fn panned(self, by: Point) -> Self {
        Self {
            origin: self.to_board(Point::new(-by.x, -by.y)),
            ..self
        }
    }

    /// Multiplies the zoom, `around` (in the view) staying over the same point of the board.
    #[must_use]
    pub fn zoomed(self, around: Point, factor: f32) -> Self {
        if !factor.is_finite() {
            return self;
        }
        let zoom = (self.zoom * factor).clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let fixed = self.to_board(around);
        Self {
            origin: Point::new(fixed.x - around.x / zoom, fixed.y - around.y / zoom),
            zoom,
        }
    }

    /// Centres `content` in the view with some air around, without magnifying it.
    pub fn showing(content: Rect, view: Size) -> Self {
        const AIR: f32 = 48.0;
        let room = |length: f32| (length - 2.0 * AIR).max(length / 2.0);
        let zoom = (room(view.width) / content.width)
            .min(room(view.height) / content.height)
            // Also what an empty content or an empty view comes down to.
            .clamp(Self::MIN_ZOOM, 1.0);
        let zoom = if zoom.is_nan() { 1.0 } else { zoom };
        let center = content.center();
        Self {
            origin: Point::new(
                center.x - view.width / 2.0 / zoom,
                center.y - view.height / 2.0 / zoom,
            ),
            zoom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const VIEW: Size = Size::new(800.0, 600.0);

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 0.05
    }

    #[test]
    fn zooming_stops_at_both_limits() {
        let center = Point::new(400.0, 300.0);
        let closest = Viewport::default().zoomed(center, 1_000.0);
        let furthest = Viewport::default().zoomed(center, 0.000_1);
        assert_eq!(
            (closest.zoom, furthest.zoom),
            (Viewport::MAX_ZOOM, Viewport::MIN_ZOOM)
        );
    }

    #[test]
    fn small_content_is_centred_but_not_magnified() {
        let viewport = Viewport::showing(Rect::new(100.0, 100.0, 10.0, 10.0), VIEW);
        assert!((viewport.zoom - 1.0).abs() < f32::EPSILON);
        let center = viewport.to_screen(Point::new(105.0, 105.0));
        assert!(close(center, Point::new(400.0, 300.0)));
    }

    #[test]
    fn large_content_fits_in_the_view() {
        let content = Rect::new(-2_000.0, 0.0, 4_000.0, 500.0);
        let shown = Viewport::showing(content, VIEW).rect_to_screen(content);
        assert!(shown.x >= 0.0 && shown.right() <= VIEW.width);
    }

    #[test]
    fn tall_content_fits_in_the_view_too() {
        let content = Rect::new(0.0, -2_000.0, 500.0, 4_000.0);
        let shown = Viewport::showing(content, VIEW).rect_to_screen(content);
        assert!(shown.y >= 0.0 && shown.bottom() <= VIEW.height);
    }

    #[test]
    fn less_of_the_board_can_be_seen_from_closer() {
        let viewport = Viewport {
            origin: Point::new(30.0, 40.0),
            zoom: 2.0,
        };
        assert_eq!(viewport.visible(VIEW), Rect::new(30.0, 40.0, 400.0, 300.0));
    }

    #[test]
    fn an_empty_board_is_shown_at_its_natural_size() {
        let nothing = Viewport::showing(Rect::default(), Size::default());
        assert!(nothing.zoom.is_finite() && nothing.origin.x.is_finite());
    }

    fn any_viewport() -> impl Strategy<Value = Viewport> {
        (-500.0_f32..500.0, -500.0_f32..500.0, 0.2_f32..6.0).prop_map(|(x, y, zoom)| Viewport {
            origin: Point::new(x, y),
            zoom,
        })
    }

    fn any_point() -> impl Strategy<Value = Point> {
        (0.0_f32..800.0, 0.0_f32..600.0).prop_map(|(x, y)| Point::new(x, y))
    }

    proptest! {
        #[test]
        fn screen_and_board_coordinates_convert_both_ways(
            viewport in any_viewport(),
            point in any_point(),
        ) {
            prop_assert!(close(viewport.to_screen(viewport.to_board(point)), point));
        }

        #[test]
        fn zooming_keeps_the_point_under_the_pointer(
            viewport in any_viewport(),
            pointer in any_point(),
            factor in 0.2_f32..5.0,
        ) {
            let zoomed = viewport.zoomed(pointer, factor);
            prop_assert!(close(zoomed.to_screen(viewport.to_board(pointer)), pointer));
        }

        #[test]
        fn panning_moves_the_board_with_the_pointer(
            viewport in any_viewport(),
            from in any_point(),
            to in any_point(),
        ) {
            let panned = viewport.panned(Point::new(to.x - from.x, to.y - from.y));
            prop_assert!(close(panned.to_screen(viewport.to_board(from)), to));
        }
    }
}
