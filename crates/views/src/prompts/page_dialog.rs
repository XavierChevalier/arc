//! `alert`, `confirm` and `prompt`: words of a page, in a window that says so.

use super::page_text;
use super::sheet::{Sheet, answer, quoted};
use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::features::prompts::{Answer, Prompt};
use solstice_application::ports::engine::DialogKind;
use solstice_ui::controls::{ButtonLook, button, text_input};
use solstice_ui::prelude::*;

const REPLY: &str = "reply";
/// A page that has more to say has a page for it.
const LETTERS: usize = 2_000;
/// The lines in sight; the others scroll, and never push the answers away.
const LINES: f32 = 8.0;

pub(super) struct Speech<'a> {
    pub site: &'a str,
    pub kind: DialogKind,
    pub message: &'a str,
    pub default_text: &'a str,
}

pub(super) fn view(view: &View<'_>, prompt: &Prompt, speech: &Speech<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let sheet = Sheet::new(view, prompt, "globe", words.ask_site_says(speech.site));
    // The way out of a page that never stops asking.
    let mut sheet = sheet.aside(words.ask_silence(), Answer::RefuseAlways);
    let message = page_text::plain(speech.message, LETTERS);
    if !message.is_empty() {
        let height = LINES * tokens.fonts.body.line_height;
        let message = lettering::body(tokens, message).shrink(0.0);
        let message = column().max_height(height).scroll_y().child(message);
        sheet = sheet.body(quoted(view, message));
    }
    if speech.kind != DialogKind::Alert {
        let cancel = sheet.button(ButtonLook::Plain, words.ask_cancel(), Answer::Refuse);
        sheet = sheet.action(cancel);
    }
    if speech.kind != DialogKind::Prompt {
        let accept = sheet.button(ButtonLook::Primary, words.ask_dialog_ok(), Answer::Accept);
        return sheet.action(accept.autofocus()).modal(|card| card);
    }
    let reply = text_field(speech.default_text)
        .kept(REPLY)
        .select_all_on_focus();
    let reply = text_input(tokens, words.ask_dialog_answer(), reply).shrink(0.0);
    let send = button(tokens, ButtonLook::Primary, words.ask_dialog_ok()).sends();
    let prompt = prompt.id;
    sheet
        .body(reply.autofocus())
        .action(send)
        .modal(move |card| {
            card.on_send(move |entries| {
                let text = entries.text(REPLY).to_owned();
                answer(prompt, Answer::Text(text))
            })
        })
}
