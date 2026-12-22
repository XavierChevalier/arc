use super::{Align, Direction, Edges, Justify, Length, Prop, ScrollAxis, Styled, percent};

/// Size and placement. Follows the flexible box model of the web, in logical pixels.
#[expect(
    clippy::return_self_not_must_use,
    reason = "the types that implement it are marked instead"
)]
pub trait LayoutStyle: Styled {
    fn direction(self, direction: Direction) -> Self {
        self.with(Prop::Direction(direction))
    }

    /// Lets children continue on another line.
    fn wrap(self) -> Self {
        self.with(Prop::Wrap)
    }

    /// Space between children, in both directions.
    fn gap(self, gap: f32) -> Self {
        self.gap_x(gap).gap_y(gap)
    }

    fn gap_x(self, gap: f32) -> Self {
        self.with(Prop::GapX(gap))
    }

    fn gap_y(self, gap: f32) -> Self {
        self.with(Prop::GapY(gap))
    }

    /// Aligns children across the direction of the container.
    fn align(self, align: Align) -> Self {
        self.with(Prop::AlignItems(align))
    }

    /// Aligns the lines of a wrapping container.
    fn align_lines(self, align: Align) -> Self {
        self.with(Prop::AlignLines(align))
    }

    /// Distributes children along the direction of the container.
    fn justify(self, justify: Justify) -> Self {
        self.with(Prop::Justify(justify))
    }

    /// Puts children in the middle, both ways.
    fn centered(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    /// Overrides the alignment chosen by the parent.
    fn align_self(self, align: Align) -> Self {
        self.with(Prop::AlignSelf(align))
    }

    /// Share of the free space this element takes.
    fn grow(self, share: f32) -> Self {
        self.with(Prop::Grow(share))
    }

    /// Takes all the free space, whatever the size of the content.
    fn fill_space(self) -> Self {
        self.grow(1.0).basis(0.0).min_width(0.0).min_height(0.0)
    }

    /// Share of the missing space this element gives up; 0 keeps its size.
    fn shrink(self, share: f32) -> Self {
        self.with(Prop::Shrink(share))
    }

    /// Size along the parent before growing and shrinking.
    fn basis(self, basis: impl Into<Length>) -> Self {
        self.with(Prop::Basis(basis.into()))
    }

    fn width(self, width: impl Into<Length>) -> Self {
        self.with(Prop::Width(width.into()))
    }

    fn height(self, height: impl Into<Length>) -> Self {
        self.with(Prop::Height(height.into()))
    }

    fn size(self, width: impl Into<Length>, height: impl Into<Length>) -> Self {
        self.width(width).height(height)
    }

    /// The same width and height.
    fn square(self, side: f32) -> Self {
        self.size(side, side)
    }

    fn full_width(self) -> Self {
        self.width(percent(100.0))
    }

    fn full_height(self) -> Self {
        self.height(percent(100.0))
    }

    fn full(self) -> Self {
        self.full_width().full_height()
    }

    fn min_width(self, width: impl Into<Length>) -> Self {
        self.with(Prop::MinWidth(width.into()))
    }

    fn min_height(self, height: impl Into<Length>) -> Self {
        self.with(Prop::MinHeight(height.into()))
    }

    fn max_width(self, width: impl Into<Length>) -> Self {
        self.with(Prop::MaxWidth(width.into()))
    }

    fn max_height(self, height: impl Into<Length>) -> Self {
        self.with(Prop::MaxHeight(height.into()))
    }

    /// Width divided by height.
    fn aspect_ratio(self, ratio: f32) -> Self {
        self.with(Prop::AspectRatio(ratio))
    }

    fn padding(self, padding: f32) -> Self {
        self.with(Prop::Padding(Edges::all(Some(padding))))
    }

    fn padding_x(self, padding: f32) -> Self {
        self.with(Prop::Padding(horizontal(padding)))
    }

    fn padding_y(self, padding: f32) -> Self {
        self.with(Prop::Padding(vertical(padding)))
    }

    fn padding_left(self, padding: f32) -> Self {
        self.with(Prop::Padding(left(padding)))
    }

    fn padding_right(self, padding: f32) -> Self {
        self.with(Prop::Padding(right(padding)))
    }

    fn padding_top(self, padding: f32) -> Self {
        self.with(Prop::Padding(top(padding)))
    }

    fn padding_bottom(self, padding: f32) -> Self {
        self.with(Prop::Padding(bottom(padding)))
    }

    fn margin(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(Edges::all(Some(margin.into()))))
    }

    /// `Length::Auto` on both sides centres the element.
    fn margin_x(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(horizontal(margin.into())))
    }

    fn margin_y(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(vertical(margin.into())))
    }

    /// `Length::Auto` pushes the element to the right.
    fn margin_left(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(left(margin.into())))
    }

    fn margin_right(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(right(margin.into())))
    }

    fn margin_top(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(top(margin.into())))
    }

    fn margin_bottom(self, margin: impl Into<Length>) -> Self {
        self.with(Prop::Margin(bottom(margin.into())))
    }

    /// Takes the element out of the flow; `left`, `top`, `right`, `bottom` place it in its parent.
    fn absolute(self) -> Self {
        self.with(Prop::Absolute)
    }

    /// Distance to the four edges of the parent; implies [`Self::absolute`].
    fn inset(self, inset: impl Into<Length>) -> Self {
        self.absolute()
            .with(Prop::Inset(Edges::all(Some(inset.into()))))
    }

    fn left(self, inset: impl Into<Length>) -> Self {
        self.with(Prop::Inset(left(inset.into())))
    }

    fn right(self, inset: impl Into<Length>) -> Self {
        self.with(Prop::Inset(right(inset.into())))
    }

    fn top(self, inset: impl Into<Length>) -> Self {
        self.with(Prop::Inset(top(inset.into())))
    }

    fn bottom(self, inset: impl Into<Length>) -> Self {
        self.with(Prop::Inset(bottom(inset.into())))
    }

    /// Cuts descendants at the rounded edge of the element.
    fn clip(self) -> Self {
        self.with(Prop::Clip)
    }

    /// Lets the content be larger than the element and moves it with the wheel, the keyboard or
    /// the scrollbar. Children keep their size along that direction. The position belongs to the
    /// toolkit and follows the identity of the element.
    fn scroll(self, axis: ScrollAxis) -> Self {
        self.with(Prop::Scroll(axis))
    }

    fn scroll_y(self) -> Self {
        self.scroll(ScrollAxis::Vertical)
    }

    fn scroll_x(self) -> Self {
        self.scroll(ScrollAxis::Horizontal)
    }

    /// Stays at the top of the closest element that scrolls while its parent is in sight. The next
    /// sticky sibling pushes it out. Content passes under it: give it a fill.
    fn sticky(self) -> Self {
        self.with(Prop::Sticky)
    }
}

impl<T: Styled> LayoutStyle for T {}

fn left<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        left: Some(value),
        ..Edges::all(None)
    }
}

fn right<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        right: Some(value),
        ..Edges::all(None)
    }
}

fn top<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        top: Some(value),
        ..Edges::all(None)
    }
}

fn bottom<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        bottom: Some(value),
        ..Edges::all(None)
    }
}

fn horizontal<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        left: Some(value),
        right: Some(value),
        ..Edges::all(None)
    }
}

fn vertical<T: Copy>(value: T) -> Edges<Option<T>> {
    Edges {
        top: Some(value),
        bottom: Some(value),
        ..Edges::all(None)
    }
}
