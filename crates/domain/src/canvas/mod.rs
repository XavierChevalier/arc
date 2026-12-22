//! Boards (free-form canvases) and notes.
//!
//! A [`Board`] is a stack of shapes. [`BoardEditor`] changes it one [`Edit`] at a time and can take
//! back every one of them; the rest is geometry for the pointer: what is under it, how a handle
//! stretches a selection, where a moving shape snaps. A [`Note`] is Markdown, read by
//! [`markdown`].

mod edit;
mod editor;
mod history;
mod hit;
pub mod markdown;
mod model;
mod note;
mod resize;
mod snap;
mod stroke;
mod viewport;

pub use edit::{Edit, Order, Style};
pub use editor::BoardEditor;
pub use model::{Board, Note, Shape, ShapeId, ShapeKind};
pub use resize::Handle;
pub use snap::{Guide, SnappedMove, SnappedResize, snap_move, snap_resize};
pub use stroke::simplified;
pub use viewport::Viewport;
