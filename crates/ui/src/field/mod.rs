//! Editing a text, without anything to look at: what keys mean, where the caret goes, what undo
//! brings back.

mod boundaries;
mod display;
mod editor;
mod history;
mod keymap;

pub(crate) use boundaries::{paragraph_at, previous_grapheme, word_at};
pub(crate) use display::Display;
pub(crate) use editor::{Editor, Selection, Step};
pub(crate) use keymap::{Command, Destination, command};
