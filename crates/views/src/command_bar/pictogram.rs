//! The small picture at the start of a row.

use super::signs;
use crate::Element;
use crate::images::ImageKey;
use crate::sidebar::face::icon_of_own_page;
use crate::sidebar::{GLYPHS, glyph};
use crate::view::View;
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::{Suggestion, SuggestionTarget};
use solstice_ui::prelude::*;

const SIDE: f32 = 18.0;

pub(super) fn view(view: &View<'_>, row: &Suggestion) -> Element {
    let given = row.icon.as_deref();
    let element = match &row.target {
        SuggestionTarget::Space { .. } => given.and_then(|name| space(view, name)),
        _ => given.and_then(|address| favicon(view, address)),
    };
    element
        .unwrap_or_else(|| {
            icon(usual(view, &row.target))
                .square(SIDE)
                .color(view.tokens().colors.text_muted)
        })
        .shrink(0.0)
        .decorative()
}

fn usual(view: &View<'_>, target: &SuggestionTarget) -> &'static str {
    match target {
        SuggestionTarget::Tab { tab, .. } => own_page(view, *tab).unwrap_or("globe"),
        SuggestionTarget::Navigate { .. } => "globe",
        SuggestionTarget::Search { .. } => "search",
        SuggestionTarget::History { .. } => "history",
        SuggestionTarget::Archived { .. } => "archive",
        SuggestionTarget::Space { .. } => "circle",
        SuggestionTarget::Action { id } => signs::of_action(id).unwrap_or("bolt"),
        SuggestionTarget::Calculation { .. } => "calculator",
    }
}

/// The settings, a board, a note… look the same as in the sidebar.
fn own_page(view: &View<'_>, tab: TabId) -> Option<&'static str> {
    view.state.internal_page(tab).as_ref().map(icon_of_own_page)
}

fn favicon(view: &View<'_>, address: &str) -> Option<Element> {
    let key = ImageKey::Favicon(address.to_owned());
    let ready = view.images.picture(&key)?;
    Some(picture(ready.texture).square(SIDE).radius(4.0))
}

/// The icon of a space is an emoji, or the name of one of ours.
fn space(view: &View<'_>, name: &str) -> Option<Element> {
    let is_name = |byte: u8| byte.is_ascii_lowercase() || byte == b'-';
    if name.bytes().all(is_name) && !GLYPHS.contains(&name) {
        return None;
    }
    Some(glyph(name, SIDE).color(view.tokens().colors.text_muted))
}
