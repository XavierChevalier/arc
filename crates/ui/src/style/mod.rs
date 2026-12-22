//! How an element is laid out and painted.
//!
//! A view never builds a [`Style`]: it chains the methods of [`LayoutStyle`], [`PaintStyle`] and
//! [`TextStyle`] on an element, or on the [`Refinement`] given to a state such as `when_hovered`.
//! Each call records a property. When the state of the element is known, the properties that apply
//! are replayed in order over the defaults, and the result is the style.

mod layout_methods;
mod length;
mod paint_methods;
mod prop;
mod property;
mod resolved;
mod state;
mod text_methods;

pub use layout_methods::LayoutStyle;
pub use length::{Edges, Length, percent};
pub use paint_methods::{PaintStyle, linear_gradient};
pub use prop::Prop;
pub use property::Property;
pub(crate) use property::{NUMBERS, Numbers, Properties};
pub use resolved::{
    Align, Anchor, AnchorTarget, Direction, Family, Justify, LineMode, ScrollAxis, Side, TextAlign,
};
pub(crate) use resolved::{BoxStyle, Look, Style, Type};
pub use state::{Refinement, State};
pub(crate) use state::{StateSet, StateStyles};
pub use text_methods::{TextStyle, weight};

/// Anything that collects style properties.
pub trait Styled: Sized {
    /// Records a property; the last one recorded wins.
    #[must_use]
    fn with(self, prop: Prop) -> Self;
}
