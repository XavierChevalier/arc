//! Declarative UI toolkit.
//!
//! A view is a pure function returning an element tree. The toolkit lays it out, resolves
//! animations, routes input back as plain messages, exposes an accessibility tree, and paints a
//! [`scene::Scene`]: a list of drawing commands that knows nothing about the GPU. Views are
//! therefore testable without a window, and the renderer without a view.
//!
//! # A view
//!
//! ```
//! use solstice_ui::prelude::*;
//!
//! #[derive(Clone)]
//! enum Message {
//!     Open(u64),
//!     Close(u64),
//! }
//!
//! fn tab_row(id: u64, title: &str, active: bool) -> Element<Message> {
//!     row()
//!         .key(("tab", id))
//!         .role(Role::Tab)
//!         .selected(active)
//!         .hover_group()
//!         .height(34.0)
//!         .gap(8.0)
//!         .padding_x(10.0)
//!         .radius(9.0)
//!         .when_hovered(|s| s.fill(Color::BLACK.alpha(0.05)))
//!         .when_selected(|s| s.fill(Color::WHITE))
//!         .on_click(Message::Open(id))
//!         .on_middle_click(Message::Close(id))
//!         .child(text(title.to_owned()).truncate().fill_space())
//!         .child(
//!             icon("close")
//!                 .label("Close tab")
//!                 .opacity(0.0)
//!                 .when_group_hovered(|s| s.opacity(1.0))
//!                 .on_click(Message::Close(id)),
//!         )
//! }
//! # let _ = tab_row(1, "News", true);
//! ```
//!
//! # A frame
//!
//! [`Ui::frame`] flattens the tree (`tree`), decides who has the focus, resolves styles, computes
//! sizes and positions (`layout`), then paints (`paint`). [`Ui::handle`] interprets input against
//! the last tree and returns messages. Nothing reads a clock: time is an argument of both, and
//! [`Wake`] says when to come back.
//!
//! What must survive from one frame to the next is kept in `memory`, by type and by the identity
//! of the element, and dropped with the element. This is where animations, scroll positions and
//! text selections belong; views never see them.
//!
//! # Ready-made parts
//!
//! [`controls`] has the buttons, fields, menus and dialogs of an application, dressed by the
//! [`controls::Tokens`] it is given. [`gallery`] shows each of them in its states, to be drawn and
//! compared with reference pictures.
//!
//! # Tests
//!
//! [`testing::Harness`] shows a view without a window and uses it as a person would.

pub mod controls;
pub mod gallery;
pub mod geometry;
pub mod input;
pub mod motion;
pub mod scene;
pub mod testing;

mod element;
mod field;
mod fingerprint;
mod layout;
mod memory;
mod paint;
mod semantics;
mod style;
mod text;
mod time;
mod tree;
mod ui;

pub use accesskit;
pub use accesskit::Role;
pub use element::{
    Adjustable, ArrowKeys, Carried, Click, Drag, DragPhase, Element, ElementId, ElementKey,
    Entries, FileDrop, Highlight, Presence, Rows, Spot, Swipe, TextField, Throw, Wheel, clockwork,
    column, custom, gauge, icon, page_surface, picture, row, spacer, text, text_field,
    virtual_list,
};
pub use geometry::{Point, Size, Transform, Viewport};
pub use input::{
    Chord, Cursor, Input, Key, KeyInput, Modifiers, NativeKey, Platform, PointerButton, WheelDelta,
};
pub use style::{
    Align, Anchor, AnchorTarget, Direction, Edges, Family, Justify, LayoutStyle, Length, LineMode,
    PaintStyle, Prop, Property, Refinement, ScrollAxis, Side, State, Styled, TextAlign, TextStyle,
    linear_gradient, percent, weight,
};
pub use text::Fonts;
pub use time::{Time, Wake};
pub use ui::{
    Buttons, ClipboardRequest, FocusMove, Frame, Lift, Passthrough, Response, Stats, SurfaceEvent,
    SurfacePlacement, TextInputArea, Ui,
};

/// Everything a view needs.
pub mod prelude {
    pub use crate::scene::{Color, Corners, Rect, Shadow, TextureId};
    pub use crate::{
        Adjustable, Align, ArrowKeys, Carried, Click, Cursor, Direction, Drag, DragPhase, Element,
        FileDrop, Highlight, Justify, Key, LayoutStyle, Length, Modifiers, PaintStyle, Point,
        Presence, Property, Refinement, Role, Rows, Side, Styled, Swipe, TextAlign, TextStyle,
        Wheel, clockwork, column, custom, gauge, icon, linear_gradient, motion, page_surface,
        percent, picture, row, spacer, text, text_field, virtual_list, weight,
    };
}
