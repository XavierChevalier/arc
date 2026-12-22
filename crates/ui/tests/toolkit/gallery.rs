//! The gallery: pictures of every control, always the same.

use crate::support::quads;
use solstice_ui::Fonts;
use solstice_ui::accesskit::Role;
use solstice_ui::controls::Tokens;
use solstice_ui::gallery::{self, Story, Theme};
use solstice_ui::prelude::Color;
use solstice_ui::scene::Command;
use std::collections::HashSet;

fn each(mut check: impl FnMut(&Story, &Theme, &Fonts)) {
    let fonts = Fonts::embedded();
    for story in gallery::stories() {
        for theme in gallery::themes() {
            check(&story, &theme, &fonts);
        }
    }
}

#[test]
fn every_story_has_its_own_name() {
    let stories = gallery::stories();
    let names: HashSet<_> = stories.iter().map(Story::name).collect();
    assert_eq!(names.len(), stories.len());
    assert!(
        stories
            .iter()
            .all(|story| story.size().width > 0.0 && story.size().height > 0.0)
    );
}

#[test]
fn a_story_gives_the_same_picture_every_time() {
    let fonts = Fonts::embedded();
    each(|story, theme, shared| {
        // Glyphs are named after the fonts of the renderer: the same ones must be used twice.
        let first = story.show(theme, shared, 2.0);
        assert_eq!(first, story.show(theme, shared, 2.0), "{}", story.name());
        let other = story.show(theme, &fonts, 2.0);
        assert_eq!(
            first.commands.len(),
            other.commands.len(),
            "{}",
            story.name()
        );
    });
}

#[test]
fn a_theme_changes_the_colours_and_nothing_else() {
    let fonts = Fonts::embedded();
    for story in gallery::stories() {
        let [light, dark] = gallery::themes().map(|theme| story.show(&theme, &fonts, 1.0));
        let shapes = |scene| {
            quads(scene)
                .into_iter()
                .map(|quad| quad.rect)
                .collect::<Vec<_>>()
        };
        assert_eq!(shapes(&light), shapes(&dark), "{}", story.name());
        assert_ne!(light, dark, "{}", story.name());
    }
}

/// A picture that cuts its subject would hide a defect.
#[test]
fn everything_fits_in_the_picture() {
    each(|story, theme, fonts| {
        let mut stage = story.stage(theme, fonts, 1.0);
        let size = story.size();
        let update = stage.ui().accessibility_tree();
        for (_, node) in &update.nodes {
            let scrolls_away =
                matches!(node.role(), Role::ListItem | Role::Heading | Role::TextRun);
            let Some(bounds) = node.bounds().filter(|_| !scrolls_away) else {
                continue;
            };
            let fits = bounds.x0 >= 0.0
                && bounds.y0 >= 0.0
                && bounds.x1 <= size.width.into()
                && bounds.y1 <= size.height.into();
            assert!(
                fits,
                "{:?} {:?} of {}",
                node.role(),
                node.label(),
                story.name()
            );
        }
    });
}

#[test]
fn everything_that_takes_the_focus_has_a_name_and_no_key_is_given_twice() {
    each(|story, theme, fonts| {
        let mut stage = story.stage(theme, fonts, 1.0);
        assert_eq!(
            stage.ui().duplicate_keys(),
            [] as [String; 0],
            "{}",
            story.name()
        );
        let update = stage.ui().accessibility_tree();
        for (_, node) in &update.nodes {
            let reachable = node.supports_action(solstice_ui::accesskit::Action::Focus);
            let container = matches!(node.role(), Role::Menu | Role::ListBox);
            let named = node.label().is_some_and(|label| !label.is_empty());
            assert!(
                !reachable || container || named,
                "{:?} of {}",
                node.role(),
                story.name()
            );
        }
        // The tree must also hold together for those who read it.
        accesskit_consumer::Tree::new(update, true);
    });
}

fn luminance(color: Color) -> f32 {
    let linear = |value: f32| {
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn the_words_of_the_gallery_are_readable() {
    let laid = |veil: Color, below: Color| below.mix(Color { a: 1.0, ..veil }, veil.a);
    for Theme {
        name,
        tokens: Tokens { colors, .. },
        backdrop,
    } in gallery::themes()
    {
        for below in [backdrop, colors.panel] {
            let veils = [
                colors.surface,
                colors.hover,
                colors.pressed,
                colors.selected,
            ];
            let grounds = veils
                .map(|veil| laid(veil, below))
                .into_iter()
                .chain([below]);
            for ground in grounds {
                for (word, ink) in [("text", colors.text), ("muted", colors.text_muted)] {
                    let found = contrast(ink, ground);
                    assert!(found >= 4.5, "{name} {word} {found} on {ground:?}");
                }
            }
        }
        let signals = [
            colors.info,
            colors.success,
            colors.warning,
            colors.danger,
            colors.accent,
        ];
        for signal in signals {
            let found = contrast(signal, colors.panel);
            assert!(found >= 4.5, "{name} {signal:?} {found}");
        }
        assert!(contrast(colors.on_accent, colors.accent) >= 4.5, "{name}");
    }
}

#[test]
fn stories_draw_words_where_there_are_words() {
    each(|story, theme, fonts| {
        let scene = story.show(theme, fonts, 1.0);
        let wordless = [
            "icon-buttons",
            "toggles",
            "sliders",
            "progress",
            "progress-unknown",
        ];
        let words = scene
            .commands
            .iter()
            .any(|command| matches!(command, Command::Text(_)));
        assert!(
            words || wordless.contains(&story.name()),
            "{}",
            story.name()
        );
    });
}

/// Whatever opens moves to stay in the window: a small picture would show it out of place.
#[test]
fn what_is_open_has_the_room_it_needs() {
    let opened = [
        ("menu", "Copy link"),
        ("menu-keyboard", "Copy link"),
        ("select-open", "Meadow"),
        ("popover", "Permissions"),
    ];
    each(|story, theme, fonts| {
        let Some((name, inside)) = opened.iter().find(|(name, _)| *name == story.name()) else {
            return;
        };
        let mut stage = story.stage(theme, fonts, 1.0);
        let shown = stage.bounds(*inside);
        let size = story.size();
        stage.resize(size.width + 300.0, size.height + 300.0);
        stage.settle();
        assert_eq!(shown, stage.bounds(*inside), "{name}");
    });
}
