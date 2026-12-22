//! The small picture at the start of a row.

use crate::Element;
use crate::images::ImageKey;
use crate::view::View;
use solstice_domain::omnibox::{Suggestion, SuggestionTarget};
use solstice_domain::shortcuts::{Category, action};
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
            icon(usual(&row.target))
                .square(SIDE)
                .color(view.tokens().colors.text_muted)
        })
        .shrink(0.0)
        .decorative()
}

fn usual(target: &SuggestionTarget) -> &'static str {
    match target {
        SuggestionTarget::Navigate { .. } | SuggestionTarget::Tab { .. } => "globe",
        SuggestionTarget::Search { .. } => "search",
        SuggestionTarget::History { .. } => "history",
        SuggestionTarget::Archived { .. } => "archive",
        SuggestionTarget::Space { .. } => "circle",
        SuggestionTarget::Action { id } => {
            action(id).map_or("bolt", |action| of_category(action.category))
        }
        SuggestionTarget::Calculation { .. } => "calculator",
    }
}

const fn of_category(category: Category) -> &'static str {
    match category {
        Category::Tabs => "sidebar",
        Category::Spaces => "sun",
        Category::Splits => "split-right",
        Category::Page => "globe",
        Category::View => "zoom-in",
        Category::Windows => "window",
        Category::Library => "library",
        Category::Tweaks => "sliders",
        Category::Application => "bolt",
    }
}

fn favicon(view: &View<'_>, address: &str) -> Option<Element> {
    let key = ImageKey::Favicon(address.to_owned());
    let ready = view.images.picture(&key)?;
    Some(picture(ready.texture).square(SIDE).radius(4.0))
}

/// The icon of a space is an emoji, or the name of one of ours.
fn space(view: &View<'_>, name: &str) -> Option<Element> {
    if name.is_empty() {
        return None;
    }
    if name
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
    {
        let known = GLYPHS.iter().find(|glyph| **glyph == name)?;
        let color = view.tokens().colors.text_muted;
        return Some(icon(known).square(SIDE).color(color));
    }
    let emoji = text(name.to_owned()).font(15.0, SIDE).single_line();
    Some(row().square(SIDE).centered().child(emoji))
}

/// Those that say something about a space.
const GLYPHS: &[&str] = &[
    "board",
    "bolt",
    "book",
    "bookmark",
    "briefcase",
    "brush",
    "calendar",
    "camera",
    "circle",
    "code",
    "coffee",
    "flag",
    "folder",
    "globe",
    "grid",
    "heart",
    "home",
    "image",
    "key",
    "leaf",
    "library",
    "map-pin",
    "moon",
    "music",
    "note",
    "palette",
    "pen",
    "puzzle",
    "rss",
    "screen",
    "shield",
    "sparkle",
    "star",
    "sun",
    "tag",
    "target",
    "user",
    "users",
    "video",
    "window-private",
];
