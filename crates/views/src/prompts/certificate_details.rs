//! What the certificate says, and the way around the warning, behind one more press.

use super::certificate::Doubt;
use super::page_text;
use super::sheet::answer;
use crate::Element;
use crate::stage::lettering;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::prompts::{Answer, Prompt};
use solstice_ui::controls::{ButtonLook, Tokens, button, popover, separator};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

const NAME: usize = 200;

/// Owns its words: a popup is built after the view is gone.
pub(super) struct Details {
    tokens: Tokens,
    title: Written,
    lines: Vec<(Written, String)>,
    code: Option<(Written, String)>,
    open: (Written, Command),
}

impl Details {
    pub(super) fn new(
        view: &View<'_>,
        prompt: &Prompt,
        doubt: &Doubt<'_>,
        last_day: Option<String>,
    ) -> Self {
        let words = view.words;
        let certificate = doubt.certificate;
        let named = |label: Written, name: Option<&String>| {
            let name = page_text::plain_line(name?, NAME);
            (!name.is_empty()).then_some((label, name))
        };
        let lines = [
            named(words.certificate_subject(), certificate.map(|c| &c.subject)),
            named(words.certificate_issuer(), certificate.map(|c| &c.issuer)),
            last_day.map(|day| (words.certificate_valid_until(), day)),
            Some((words.certificate_code(), doubt.reason.to_owned())),
        ];
        let print = certificate.map(|c| &c.fingerprint);
        Self {
            tokens: view.look.on_panel(),
            title: words.certificate_details(),
            lines: lines.into_iter().flatten().collect(),
            code: named(words.certificate_fingerprint(), print),
            open: (
                words.certificate_open_anyway(),
                answer(prompt.id, Answer::Accept),
            ),
        }
    }

    pub(super) fn build(&self) -> Element {
        let tokens = &self.tokens;
        let lines = self.lines.iter().map(|(label, value)| {
            let label = lettering::muted(tokens, label.clone());
            let value = lettering::body(tokens, value.clone()).max_lines(3);
            row()
                .align(Align::Start)
                .gap(12.0)
                .child(label.width(96.0).shrink(0.0))
                .child(value.fill_space())
        });
        let code = self.code.iter().map(|(label, value)| {
            let value = lettering::code(tokens, breakable(value));
            let label = lettering::muted(tokens, label.clone());
            column().gap(2.0).child(label).child(value)
        });
        let (words, open) = self.open.clone();
        let open = button(tokens, ButtonLook::Quiet, words)
            .color(tokens.colors.danger)
            .align_self(Align::Start)
            // Its words line up with those above.
            .padding_x(10.0)
            .margin_left(-10.0)
            .on_click(open);
        popover(tokens)
            .role(Role::Dialog)
            .label(self.title.clone())
            .width(360.0)
            .padding(14.0)
            .children(lines)
            .children(code)
            .child(separator(tokens))
            .child(open)
    }
}

/// A fingerprint has no space where a line could end.
fn breakable(fingerprint: &str) -> String {
    let pairs: Vec<_> = fingerprint.split(':').collect();
    let groups: Vec<_> = pairs.chunks(4).map(|group| group.join(":")).collect();
    groups.join(" ")
}
