//! A server asks for a name and a password before it answers.

use super::page_text;
use super::sheet::{Sheet, answer, quoted};
use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::prompts::{Answer, Prompt};
use solstice_application::ports::engine::Secret;
use solstice_domain::web_address::{host_of, is_local_host};
use solstice_ui::TextField;
use solstice_ui::controls::{ButtonLook, button, text_input};
use solstice_ui::prelude::*;
use std::borrow::Cow;

const USER: &str = "user";
const PASSWORD: &str = "password";
const REALM: usize = 160;

/// Who asks: a site, or the proxy in between.
pub(super) struct Server<'a> {
    pub host: &'a str,
    pub realm: &'a str,
    pub is_proxy: bool,
}

pub(super) fn view(view: &View<'_>, prompt: &Prompt, server: &Server<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let title = if server.is_proxy {
        words.ask_sign_in_proxy(server.host)
    } else {
        words.ask_sign_in(server.host)
    };
    let mut sheet = Sheet::new(view, prompt, "key", title);
    let realm = page_text::plain_line(server.realm, REALM);
    if !realm.is_empty() {
        let who = lettering::label(tokens, words.ask_site_says(server.host));
        let realm = lettering::body(tokens, realm).max_lines(2);
        sheet = sheet.body(quoted(view, column().gap(2.0).children([who, realm])));
    }
    if !server.is_proxy && is_exposed(view, prompt) {
        sheet = sheet.body(warning(view, words.ask_sign_in_exposed()));
    }
    let user = text_field("").kept(USER);
    let password = text_field("").kept(PASSWORD).password(true);
    let cancel = sheet.button(ButtonLook::Plain, words.ask_cancel(), Answer::Refuse);
    let enter = button(tokens, ButtonLook::Primary, words.ask_sign_in_action()).sends();
    let sheet = sheet
        .body(field(view, words.ask_user_name(), user, true))
        .body(field(view, words.ask_password(), password, false))
        .action(cancel)
        .action(enter);
    let prompt = prompt.id;
    sheet.modal(move |card| {
        card.on_send(move |entries| {
            let username = entries.text(USER).to_owned();
            let password = Secret::new(entries.text(PASSWORD));
            answer(prompt, Answer::Login { username, password })
        })
    })
}

fn field(
    view: &View<'_>,
    name: Cow<'static, str>,
    field: TextField<Command>,
    is_first: bool,
) -> Element {
    let tokens = &view.look.on_panel();
    let label = lettering::label(tokens, name.clone()).decorative();
    let input = text_input(tokens, name, field);
    let input = input.when(is_first, Element::autofocus);
    column().gap(4.0).shrink(0.0).child(label).child(input)
}

/// Whether the answer would travel in clear over a network.
fn is_exposed(view: &View<'_>, prompt: &Prompt) -> bool {
    let address = view.state.address(prompt.tab).unwrap_or_default();
    let host = host_of(address).unwrap_or_default();
    address.starts_with("http://") && !is_local_host(&host)
}

pub(super) fn warning(view: &View<'_>, words: Cow<'static, str>) -> Element {
    let tokens = view.tokens();
    let color = tokens.colors.warning;
    let sign = icon("warning").square(16.0).shrink(0.0).margin_top(1.0);
    row()
        .align(Align::Start)
        .gap(8.0)
        .child(sign.color(color).decorative())
        .child(lettering::body(tokens, words).fill_space())
}
