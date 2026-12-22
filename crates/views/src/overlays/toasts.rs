//! What has just happened, in a few words at the foot of the card.

use crate::Element;
use crate::prompts::page_text;
use crate::stage::frames;
use crate::view::View;
use solstice_application::features::toasts::{Message, Toast, ToastCommand};
use solstice_ui::controls::{ButtonLook, Tone, button, icon_button, toast, toasts};
use solstice_ui::prelude::*;

/// Long enough to read a few words.
const GLANCE: f64 = 4_500.0;
/// Long enough to read, decide and reach the button.
const THOUGHT: f64 = 9_000.0;
/// Letters of a message: names of files can be endless.
const LETTERS: usize = 240;

pub(crate) fn view(view: &View<'_>) -> Element {
    let messages = view.window.toasts.iter().map(|toast| message(view, toast));
    frames::placed(column().child(toasts(messages)), view.layout.card).key("toasts")
}

fn message(view: &View<'_>, shown: &Toast) -> Element {
    let tokens = view.tokens();
    let (tone, stay) = manner(shown);
    let words = page_text::plain_line(&view.words.message(&shown.message), LETTERS);
    let offer = shown.offer.as_ref().map(|(offer, _)| {
        button(tokens, ButtonLook::Quiet, view.words.offer(*offer))
            .color(tokens.colors.accent)
            .padding_x(10.0)
            .on_click(ToastCommand::Act(shown.id).into())
    });
    let dismiss = icon_button(tokens, "close", view.words.toast_dismiss());
    let dismiss = dismiss
        .color(tokens.colors.text_muted)
        .on_click(ToastCommand::Dismiss(shown.id).into());
    toast(tokens, tone, words)
        .key(("toast", shown.id.0))
        .max_width(500.0)
        .padding_right(5.0)
        .expires_after(stay, ToastCommand::Dismiss(shown.id).into())
        .children(offer)
        .child(dismiss)
}

/// How a message looks, and how long it stays.
fn manner(toast: &Toast) -> (Tone, f64) {
    let tone = match &toast.message {
        problem if problem.is_problem() => Tone::Danger,
        Message::PopupBlocked { .. } => Tone::Warning,
        Message::TabsArchived(_)
        | Message::TabsSorted
        | Message::LinkOpenedIn { .. }
        | Message::PageCoversWindow { .. }
        | Message::DownloadStarted { .. } => Tone::Neutral,
        _ => Tone::Success,
    };
    let is_plain = toast.offer.is_none() && matches!(tone, Tone::Neutral | Tone::Success);
    (tone, if is_plain { GLANCE } else { THOUGHT })
}
