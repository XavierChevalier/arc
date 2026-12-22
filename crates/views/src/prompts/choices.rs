//! Questions with two or three answers and nothing to fill in.

use super::page_text;
use super::sheet::{Sheet, quoted};
use crate::Element;
use crate::stage::{lettering, names};
use crate::view::View;
use solstice_application::features::prompts::{Answer, Departure, Prompt};
use solstice_ui::controls::ButtonLook;
use solstice_ui::prelude::*;

const NAME: usize = 200;

pub(super) fn leave(view: &View<'_>, prompt: &Prompt, site: &str, departure: Departure) -> Element {
    let words = view.words;
    let (title, action) = match departure {
        Departure::Elsewhere => (words.ask_leave(), words.ask_leave_action()),
        Departure::Tab => (words.ask_leave_closing(), words.ask_close_action()),
        Departure::Window => (words.ask_leave_window(), words.ask_close_window_action()),
        // As when files are still coming: it is the same decision.
        Departure::Browser => (words.confirm_quit(), words.confirm_quit_action()),
    };
    let sheet = Sheet::new(view, prompt, "pen", title);
    let leave = sheet.button(ButtonLook::Plain, action, Answer::Accept);
    let stay = sheet.button(ButtonLook::Primary, words.ask_stay(), Answer::Refuse);
    let hint = lettering::muted(view.tokens(), words.ask_leave_hint(site));
    let sheet = sheet.body(hint).action(leave);
    sheet.action(stay.autofocus()).modal(|card| card)
}

/// Comes while the page of the site opens: the focus stays where the user types.
pub(super) fn save_password(
    view: &View<'_>,
    prompt: &Prompt,
    site: &str,
    username: &str,
    update: bool,
) -> Element {
    let words = view.words;
    let (title, action) = if update {
        (words.ask_update_password(), words.ask_update_action())
    } else {
        (words.ask_save_password(), words.ask_save_action())
    };
    let sheet = Sheet::new(view, prompt, "key", title);
    let later = sheet.button(ButtonLook::Plain, words.ask_refuse_once(), Answer::Refuse);
    let save = sheet.button(ButtonLook::Primary, action, Answer::Accept);
    let hint = lettering::muted(view.tokens(), words.ask_save_password_hint());
    let sheet = sheet.body(account(view, site, username)).body(hint);
    let sheet = if update {
        sheet
    } else {
        sheet.aside(words.ask_save_never(), Answer::RefuseAlways)
    };
    sheet.action(later).action(save).floating()
}

/// The dots do not tell how long the password is.
fn account(view: &View<'_>, site: &str, username: &str) -> Element {
    let tokens = view.tokens();
    let username = page_text::plain_line(username, NAME);
    let username = if username.is_empty() {
        lettering::muted(tokens, view.words.ask_no_user_name())
    } else {
        lettering::body(tokens, username).weight(500)
    };
    let dots = lettering::muted(tokens, "••••••••").label(view.words.ask_password_hidden());
    let names = column()
        .fill_space()
        .child(username.truncate())
        .child(lettering::muted(tokens, site.to_owned()).truncate_start());
    quoted(
        view,
        row()
            .gap(12.0)
            .child(names.min_width(0.0))
            .child(dots.shrink(0.0)),
    )
}

/// Without an origin nobody is named, and nobody can be allowed for good.
pub(super) fn open_application(
    view: &View<'_>,
    prompt: &Prompt,
    origin: Option<&str>,
    address: &str,
) -> Element {
    let words = view.words;
    let site = origin.and_then(names::host_in);
    let site = site.unwrap_or_else(|| words.ask_unknown_site().into_owned());
    let tokens = view.tokens();
    let sheet = Sheet::new(view, prompt, "external", words.ask_open_application());
    let later = sheet.button(ButtonLook::Plain, words.ask_refuse_once(), Answer::Refuse);
    let open = sheet.button(ButtonLook::Plain, words.ask_open_action(), Answer::Accept);
    let hint = lettering::muted(tokens, words.ask_open_application_hint(&site));
    let address = lettering::code(tokens, page_text::plain_line(address, NAME));
    let address = address.color(tokens.colors.text).max_lines(2);
    let sheet = sheet.body(hint).body(quoted(view, address));
    let sheet = match origin {
        Some(_) => sheet.aside(words.ask_open_always(), Answer::AcceptAlways),
        None => sheet,
    };
    sheet.action(open).action(later.autofocus()).floating()
}

pub(super) fn dangerous_file(
    view: &View<'_>,
    prompt: &Prompt,
    site: &str,
    file_name: &str,
) -> Element {
    let words = view.words;
    let tokens = view.tokens();
    let sheet = Sheet::new(view, prompt, "warning", words.ask_dangerous_file());
    let keep = sheet.button(ButtonLook::Plain, words.ask_keep_action(), Answer::Accept);
    let discard = sheet.button(
        ButtonLook::Primary,
        words.ask_discard_action(),
        Answer::Refuse,
    );
    let picto = icon("download").square(16.0).shrink(0.0).decorative();
    // The end of the name says what the file is: it always shows.
    let name = lettering::body(tokens, page_text::plain_line(file_name, NAME));
    let name = name.weight(500).truncate_middle().fill_space();
    let file = row()
        .gap(8.0)
        .child(picto.color(tokens.colors.text_muted))
        .child(name);
    sheet
        .ink(tokens.colors.warning)
        .body(quoted(view, file))
        .body(lettering::muted(
            tokens,
            words.ask_dangerous_file_hint(site),
        ))
        .action(keep)
        .action(discard.autofocus())
        .floating()
}
