//! The screens of the browser, as pure functions of the application state.
//!
//! [`window`] turns the state of one window into an element tree; interactions come back as
//! [`Command`]s. A view owns nothing and decides nothing: what a click does is up to the core,
//! where a page goes is up to [`State::layout`]. Colours come from the palette of the space, words
//! from [`Words`].

mod accounts;
mod boards;
mod command_bar;
mod frame;
mod grants;
mod images;
mod library;
mod look;
mod menu_bar;
mod overlays;
mod prompts;
mod settings;
mod sidebar;
mod stage;
mod tweaks;
mod view;
mod welcome;
pub mod words;

pub use frame::{dress, shows_system_buttons, window};
pub use images::{ImageKey, Images, NoImages, Picture};
pub use look::Look;
pub use menu_bar::menu_bar;
pub use sidebar::DraggedItems;
pub use view::{PANE_KEY, ROWS_KEY, SIDEBAR_KEY, SURFACE_KEY, TOOLBAR_KEY, VACANT_KEY, View};
pub use words::{Catalogue, Words};

/// What the views produce.
pub(crate) type Element = solstice_ui::prelude::Element<solstice_application::Command>;
