//! Lets `taffy` read our styles directly, without converting them first.

use crate::style::{Align, BoxStyle, Direction, Edges, Justify, Length};
use taffy::{
    AlignContent, AlignItems, AlignSelf, CoreStyle, Dimension, FlexDirection, FlexWrap,
    FlexboxContainerStyle, FlexboxItemStyle, JustifyContent, LengthPercentage,
    LengthPercentageAuto, OofItemStyle, Overflow, Point, Position, Rect, Size,
};

impl CoreStyle for BoxStyle {
    type CustomIdent = String;

    fn overflow(&self) -> Point<Overflow> {
        let overflow = if self.clip {
            Overflow::Hidden
        } else {
            Overflow::Visible
        };
        Point {
            x: overflow,
            y: overflow,
        }
    }

    fn position(&self) -> Position {
        // Never `Static`: the parent is always what an absolute child refers to.
        if self.absolute {
            Position::Absolute
        } else {
            Position::Relative
        }
    }

    fn inset(&self) -> Rect<LengthPercentageAuto> {
        // The place of an anchored element is decided once its size is known.
        if self.anchored {
            Rect::length(0.0)
        } else {
            edges(self.inset, length_auto)
        }
    }

    fn size(&self) -> Size<Dimension> {
        Size {
            width: self.dimension(self.width),
            height: self.dimension(self.height),
        }
    }

    fn min_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: length_auto(self.min_width),
            height: length_auto(self.min_height),
        }
    }

    fn max_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: length_auto(self.max_width),
            height: length_auto(self.max_height),
        }
    }

    fn aspect_ratio(&self) -> Option<f32> {
        self.aspect_ratio
    }

    fn margin(&self) -> Rect<LengthPercentageAuto> {
        edges(self.margin, length_auto)
    }

    fn padding(&self) -> Rect<LengthPercentage> {
        edges(self.padding, LengthPercentage::length)
    }
}

impl OofItemStyle for BoxStyle {
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self.map(align_items)
    }
}

impl FlexboxContainerStyle for BoxStyle {
    fn flex_direction(&self) -> FlexDirection {
        match self.direction {
            Direction::Row => FlexDirection::Row,
            Direction::Column => FlexDirection::Column,
        }
    }

    fn flex_wrap(&self) -> FlexWrap {
        if self.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        }
    }

    fn gap(&self) -> Size<LengthPercentage> {
        Size {
            width: LengthPercentage::length(self.gap_x),
            height: LengthPercentage::length(self.gap_y),
        }
    }

    fn align_content(&self) -> AlignContent {
        match self.align_lines {
            Align::Start | Align::Baseline => AlignContent::FLEX_START,
            Align::Center => AlignContent::CENTER,
            Align::End => AlignContent::FLEX_END,
            Align::Stretch => AlignContent::STRETCH,
        }
    }

    fn align_items(&self) -> AlignItems {
        align_items(self.align_items)
    }

    fn justify_content(&self) -> JustifyContent {
        match self.justify {
            Justify::Start => JustifyContent::FLEX_START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::FLEX_END,
            Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
            Justify::SpaceAround => JustifyContent::SPACE_AROUND,
            Justify::SpaceEvenly => JustifyContent::SPACE_EVENLY,
        }
    }
}

impl FlexboxItemStyle for BoxStyle {
    fn flex_basis(&self) -> Dimension {
        dimension(self.basis)
    }

    fn flex_grow(&self) -> f32 {
        self.grow
    }

    fn flex_shrink(&self) -> f32 {
        self.shrink
    }

    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self.map(align_items)
    }
}

impl BoxStyle {
    fn dimension(&self, length: Length) -> Dimension {
        // A menu hanging from a small button is as wide as its own content.
        if self.anchored && length == Length::Auto {
            Dimension::max_content()
        } else {
            dimension(length)
        }
    }
}

fn dimension(length: Length) -> Dimension {
    match length {
        Length::Auto => Dimension::auto(),
        Length::Px(pixels) => Dimension::length(pixels),
        Length::Percent(percent) => Dimension::percent(percent / 100.0),
    }
}

fn length_auto(length: Length) -> LengthPercentageAuto {
    match length {
        Length::Auto => LengthPercentageAuto::auto(),
        Length::Px(pixels) => LengthPercentageAuto::length(pixels),
        Length::Percent(percent) => LengthPercentageAuto::percent(percent / 100.0),
    }
}

fn align_items(align: Align) -> AlignItems {
    match align {
        Align::Start => AlignItems::FLEX_START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::FLEX_END,
        Align::Stretch => AlignItems::STRETCH,
        Align::Baseline => AlignItems::BASELINE,
    }
}

fn edges<T, U>(edges: Edges<T>, convert: impl Fn(T) -> U) -> Rect<U> {
    Rect {
        left: convert(edges.left),
        right: convert(edges.right),
        top: convert(edges.top),
        bottom: convert(edges.bottom),
    }
}
