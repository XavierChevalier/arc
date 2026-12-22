//! The behaviour of the toolkit, seen through its public interface.

#![expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the harness lends the state to the view, however small it is"
)]

mod accessibility;
mod arriving;
mod carry_hints;
mod carrying;
mod controls;
mod dragging;
mod everything;
mod field_caret;
mod fields;
mod focus;
mod forms;
mod gallery;
mod gestures;
mod glide;
mod harness;
mod identity;
mod in_place;
mod keyboard;
mod layers;
mod layout;
mod letting_go;
mod lingering;
mod long_lists;
mod mood;
mod multiline;
mod overlays;
mod painting;
mod performance;
mod pointer;
mod popups;
mod presence;
mod robustness;
mod scripts;
mod scrolling;
mod state_styles;
mod submenus;
mod support;
mod surfaces;
mod swipes;
mod text;
mod tooltips;
mod transitions;
