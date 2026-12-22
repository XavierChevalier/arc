//! The icons of spaces and folders: an emoji, or a glyph of our own set.

use crate::Element;
use solstice_ui::prelude::*;

/// What can be chosen, from the sky to the desk.
pub(crate) const GLYPHS: [&str; 39] = [
    "sun",
    "moon",
    "cloud",
    "mountain",
    "wave",
    "leaf",
    "sparkle",
    "bolt", //
    "home",
    "heart",
    "star",
    "coffee",
    "basket",
    "plane",
    "map-pin",
    "globe", //
    "briefcase",
    "book",
    "bookmark",
    "note",
    "pen",
    "code",
    "flask",
    "puzzle", //
    "music",
    "video",
    "camera",
    "picture",
    "palette",
    "brush",
    "bell",
    "calendar", //
    "clock",
    "flag",
    "tag",
    "target",
    "key",
    "user",
    "users",
];

/// Draws the icon chosen by the user in a square.
pub(crate) fn glyph(chosen: &str, side: f32) -> Element {
    let known = GLYPHS.iter().find(|glyph| **glyph == chosen);
    let drawing = match known {
        Some(name) => icon(name).square(side),
        None => text(chosen.to_owned())
            // An emoji is as tall as its line, not as its font size.
            .font((side * 0.86).round(), side)
            .single_line(),
    };
    row()
        .square(side)
        .shrink(0.0)
        .centered()
        .child(drawing)
        .decorative()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Words;
    use solstice_application::ports::vocabulary::Language;
    use std::collections::BTreeSet;

    #[test]
    fn every_glyph_has_a_name_in_both_languages() {
        for language in [Language::English, Language::French] {
            let words = Words::new(language);
            let names: BTreeSet<_> = GLYPHS
                .iter()
                .filter_map(|glyph| words.glyph(glyph))
                .collect();
            assert_eq!(names.len(), GLYPHS.len());
        }
    }

    #[test]
    fn every_glyph_is_drawn_and_offered_once() {
        let unique: BTreeSet<_> = GLYPHS.into_iter().collect();
        assert_eq!(unique.len(), GLYPHS.len());
        for glyph in GLYPHS {
            assert!(
                solstice_render::icon_names().any(|name| name == glyph),
                "{glyph}"
            );
        }
    }
}
