//! Places floating elements next to their target and inside the window.

use crate::geometry::{Point, Size};
use crate::scene::Rect;
use crate::style::{Align, Anchor, Side};

/// Distance kept from the edges of the window.
pub(super) const MARGIN: f32 = 8.0;

/// The position of a box of `size` hanging from `target`, everything in window coordinates.
pub(super) fn hang(size: Size, target: Rect, anchor: &Anchor, window: Rect) -> Point {
    let vertical = matches!(anchor.side, Side::Above | Side::Below);
    let (target_span, window_span) = if vertical {
        (span_y(target), span_y(window))
    } else {
        (span_x(target), span_x(window))
    };
    let (across, along) = if vertical {
        (size.height, size.width)
    } else {
        (size.width, size.height)
    };
    let before = matches!(anchor.side, Side::Above | Side::Left);
    let depth = beside(across, target_span, window_span, before, anchor.gap);
    let (target_span, window_span) = if vertical {
        (span_x(target), span_x(window))
    } else {
        (span_y(target), span_y(window))
    };
    let lateral = keep_inside(
        aligned(along, target_span, anchor.align),
        along,
        window_span,
    );
    if vertical {
        Point::new(lateral, depth)
    } else {
        Point::new(depth, lateral)
    }
}

type Span = (f32, f32);

fn span_x(rect: Rect) -> Span {
    (rect.x, rect.right())
}

fn span_y(rect: Rect) -> Span {
    (rect.y, rect.bottom())
}

/// On the preferred side, or on the other one if only that one has enough room, or more of it.
fn beside(length: f32, target: Span, window: Span, before: bool, gap: f32) -> f32 {
    let room_before = target.0 - gap - window.0 - MARGIN;
    let room_after = window.1 - MARGIN - target.1 - gap;
    let (preferred, other) = if before {
        (room_before, room_after)
    } else {
        (room_after, room_before)
    };
    let before = before == (preferred >= length || preferred >= other);
    let position = if before {
        target.0 - gap - length
    } else {
        target.1 + gap
    };
    keep_inside(position, length, window)
}

fn aligned(length: f32, target: Span, align: Align) -> f32 {
    match align {
        Align::Center => f32::midpoint(target.0, target.1) - length / 2.0,
        Align::End => target.1 - length,
        Align::Start | Align::Stretch | Align::Baseline => target.0,
    }
}

/// When there is not enough room, the start stays visible.
fn keep_inside(position: f32, length: f32, window: Span) -> f32 {
    position
        .min(window.1 - MARGIN - length)
        .max(window.0 + MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::AnchorTarget;
    use proptest::prelude::*;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

    fn anchor(side: Side, align: Align) -> Anchor {
        Anchor {
            target: AnchorTarget::Parent,
            side,
            align,
            gap: 4.0,
        }
    }

    #[test]
    fn a_menu_hangs_below_its_button_when_there_is_room() {
        let button = Rect::new(50.0, 20.0, 30.0, 30.0);
        let place = hang(
            Size::new(120.0, 100.0),
            button,
            &anchor(Side::Below, Align::Start),
            WINDOW,
        );
        assert_eq!(place, Point::new(50.0, 54.0));
    }

    #[test]
    fn a_menu_flips_when_the_window_ends_too_soon() {
        let button = Rect::new(50.0, 250.0, 30.0, 30.0);
        let place = hang(
            Size::new(120.0, 100.0),
            button,
            &anchor(Side::Below, Align::Start),
            WINDOW,
        );
        assert_eq!(place, Point::new(50.0, 146.0));
    }

    #[test]
    fn the_end_of_a_menu_can_follow_the_end_of_its_button() {
        let button = Rect::new(200.0, 20.0, 60.0, 30.0);
        let place = hang(
            Size::new(100.0, 50.0),
            button,
            &anchor(Side::Below, Align::End),
            WINDOW,
        );
        assert_eq!(place, Point::new(160.0, 54.0));
    }

    proptest! {
        #[test]
        fn a_box_smaller_than_the_window_never_sticks_out(
            x in -50.0_f32..450.0, y in -50.0_f32..350.0,
            width in 1.0_f32..380.0, height in 1.0_f32..280.0,
            side in prop::sample::select(vec![Side::Above, Side::Below, Side::Left, Side::Right]),
            align in prop::sample::select(vec![Align::Start, Align::Center, Align::End]),
        ) {
            let target = Rect::new(x, y, 20.0, 20.0);
            let place = hang(Size::new(width, height), target, &anchor(side, align), WINDOW);
            prop_assert!(place.x >= 0.0 && place.x + width <= WINDOW.width + 0.01);
            prop_assert!(place.y >= 0.0 && place.y + height <= WINDOW.height + 0.01);
        }
    }
}
