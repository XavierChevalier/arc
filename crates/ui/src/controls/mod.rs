//! Ready-made controls.
//!
//! Each one is a function that returns an [`Element`](crate::Element): what is not an argument can
//! still be changed by the methods of elements, and messages are attached the usual way. Colours,
//! sizes and fonts come from [`Tokens`]; words always come from the caller.
//!
//! ```
//! use solstice_ui::controls::{ButtonLook, MenuItem, Tokens, button, icon_button, menu};
//! use solstice_ui::prelude::*;
//!
//! #[derive(Clone)]
//! enum Message {
//!     Save,
//!     Copy,
//! }
//!
//! fn toolbar(tokens: Tokens) -> Element<Message> {
//!     let actions = move || menu(&tokens, [MenuItem::new("Copy link", Message::Copy)]);
//!     row()
//!         .child(button(&tokens, ButtonLook::Primary, "Save").on_click(Message::Save))
//!         .child(icon_button(&tokens, "dots", "More").popup(actions))
//! }
//! ```

mod badge;
mod button;
mod choice;
mod dialog;
mod field;
mod menu;
mod progress;
mod select;
mod slider;
mod surface;
mod toast;
mod toggle;
mod tokens;

pub use badge::{Tone, badge, shortcut_hint};
pub use button::{ButtonLook, button, icon_button, with_icon};
pub use choice::segmented;
pub use dialog::{Dialog, dialog};
pub use field::{text_input, with_problem};
pub use menu::{MenuItem, menu};
pub use progress::{progress_bar, progress_ring};
pub use select::select;
pub use slider::slider;
pub use surface::{panel, popover, separator, tooltip, vertical_separator};
pub use toast::{toast, toasts};
pub use toggle::{checkbox, switch};
pub use tokens::{Colors, Fonts, Shapes, Tokens, TypeStyle};
