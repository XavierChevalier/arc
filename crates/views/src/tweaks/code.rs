//! For those who write: a style sheet and a script.

use super::with;
use crate::Element;
use crate::view::View;
use solstice_application::features::tweaks::{TweakCommand, TweakEditor};
use solstice_domain::tweaks::Tweak;
use solstice_ui::controls::{ButtonLook, button, text_input};
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// Not among the words: a style sheet is written the same way in every language.
const STYLE_SHEET_EXAMPLE: &str = "article { max-width: 40rem }";

pub(super) fn view(view: &View<'_>, editor: &TweakEditor, tweak: &Tweak) -> Element {
    column()
        .padding_x(16.0)
        .padding_bottom(12.0)
        .gap(16.0)
        .child(style_sheet(view, tweak))
        .child(script(view, editor, tweak))
}

fn style_sheet(view: &View<'_>, tweak: &Tweak) -> Element {
    let words = view.words;
    let edited = tweak.clone();
    let field = text_field(tweak.css.clone())
        .multiline()
        .placeholder(STYLE_SHEET_EXAMPLE)
        .on_change(move |css| with(&edited, |tweak| tweak.css = css));
    let field = text_input(view.tokens(), words.style_sheet(), field);
    part(view, words.style_sheet(), words.style_sheet_hint(), field)
}

/// Unlike the style sheet, half a script is not harmless: it waits for the user to run it.
fn script(view: &View<'_>, editor: &TweakEditor, tweak: &Tweak) -> Element {
    let words = view.words;
    let draft = editor.script.as_ref();
    let waiting = draft.is_some_and(|draft| *draft != tweak.script);
    let field = text_field(draft.unwrap_or(&tweak.script).clone())
        .multiline()
        .placeholder(words.script_example())
        .on_change(|script| TweakCommand::WriteScript(script).into())
        .on_submit(|_| TweakCommand::RunScript.into());
    let field = text_input(view.tokens(), words.script(), field);
    let run = button(view.tokens(), ButtonLook::Primary, words.run_script())
        .key("run")
        .height(26.0)
        .tooltip(run_keys())
        .on_click(TweakCommand::RunScript.into())
        .presence(Presence::fade().scale(0.9), motion::ROWS);
    let run = waiting.then_some(run);
    part(view, words.script(), words.script_hint(), field).child(
        row()
            .absolute()
            .top(-3.0)
            .right(0.0)
            .height(26.0)
            .children(run),
    )
}

const fn run_keys() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘↩"
    } else {
        "Ctrl ↩"
    }
}

fn part(
    view: &View<'_>,
    title: Cow<'static, str>,
    hint: Cow<'static, str>,
    field: Element,
) -> Element {
    let muted = view.tokens().colors.text_muted;
    let title = text(title).weight(600).heading(2).decorative();
    column()
        .fill_space()
        .min_height(0.0)
        .child(title)
        .child(text(hint).color(muted).margin_bottom(8.0))
        .child(
            field
                .mono()
                .font(12.0, 18.0)
                .padding_y(8.0)
                .fill_space()
                .min_height(0.0),
        )
}
