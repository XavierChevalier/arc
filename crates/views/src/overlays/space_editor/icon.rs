//! The picture of the space: a glyph of our own set, or an emoji.

use super::emoji::{SUGGESTED, last_emoji};
use super::{Editor, changed};
use crate::Element;
use crate::sidebar::{GLYPHS, glyph};
use crate::stage::lettering;
use solstice_ui::controls::{popover, separator, text_input};
use solstice_ui::prelude::*;

const SIDE: f32 = 36.0;
/// Choices on a line.
const COLUMNS: f32 = 8.0;
const CELL: f32 = 32.0;

/// Emoji come from the fonts of the system. One that would be an empty box is no choice.
fn suggested(editor: &Editor<'_>) -> Vec<&'static str> {
    let images = editor.view.images;
    let drawn = |emoji: &&'static str| images.draws(emoji);
    SUGGESTED.into_iter().filter(drawn).collect()
}

pub(super) fn view(editor: &Editor<'_>) -> Element {
    let (tokens, words) = (editor.tokens, editor.view.words);
    let colors = tokens.colors;
    let draft = editor.draft.clone();
    let emoji = suggested(editor);
    let sheet = move || {
        let choice = |icon: &'static str| {
            let label = words.glyph(icon).unwrap_or(icon);
            let held = draft.icon == icon;
            row()
                .key(icon)
                .square(CELL)
                .centered()
                .radius(9.0)
                .role(Role::RadioButton)
                .label(label)
                .checked(held)
                .skip_tab(!held)
                .when(held, |cell| cell.fill(colors.accent.alpha(0.25)))
                .transition(motion::TOUCH)
                .when_hovered(|s| s.fill(colors.hover))
                .when_focus_visible(|s| s.border(2.0, colors.accent))
                .on_click(changed(&draft, |draft| icon.clone_into(&mut draft.icon)))
                .dismisses()
                .child(glyph(icon, 18.0))
        };
        let group = |label, icons: &[&'static str]| {
            row()
                .role(Role::RadioGroup)
                .label(label)
                .arrow_keys(ArrowKeys::GRID)
                .wrap()
                .width(CELL * COLUMNS)
                .children(icons.iter().copied().map(choice))
        };
        let typed = {
            let draft = draft.clone();
            text_field("")
                .placeholder(words.space_emoji_hint())
                .on_change(move |typed| {
                    let icon = last_emoji(&typed).unwrap_or_else(|| draft.icon.clone());
                    changed(&draft, |draft| draft.icon = icon)
                })
        };
        let sheet = popover(&tokens)
            .role(Role::Dialog)
            .label(words.space_icon())
            .child(group(words.space_glyphs(), &GLYPHS));
        if emoji.is_empty() {
            return sheet;
        }
        sheet
            .child(separator(&tokens))
            .child(lettering::label(&tokens, words.space_emoji()).padding_x(4.0))
            .child(group(words.space_emoji(), &emoji))
            .child(text_input(&tokens, words.space_emoji_field(), typed))
    };
    row()
        .key("icon")
        .square(SIDE)
        .shrink(0.0)
        .centered()
        .radius(SIDE / 2.0)
        .fill(colors.surface)
        .border(1.0, colors.separator)
        .role(Role::Button)
        .label(words.space_icon())
        .tooltip(words.space_icon())
        .value(
            words
                .glyph(&editor.draft.icon)
                .map_or_else(|| editor.draft.icon.clone(), str::to_owned),
        )
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.pressed))
        .when_open(|s| s.fill(colors.pressed))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .popup(sheet)
        .child(glyph(&editor.draft.icon, 20.0))
}
