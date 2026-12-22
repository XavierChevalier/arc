//! A site that cannot prove who it is. Takes the place of the page: there is nothing else to see.

use super::certificate_details::Details;
use super::sheet::answer;
use crate::Element;
use crate::stage::{lettering, names};
use crate::view::View;
use solstice_application::features::prompts::{Answer, Prompt};
use solstice_application::ports::engine::CertificateSummary;
use solstice_domain::library::CivilDate;
use solstice_domain::time::{SECOND, Timestamp};
use solstice_ui::controls::{ButtonLook, button};
use solstice_ui::motion;
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) struct Doubt<'a> {
    pub url: &'a str,
    /// Such as `ERR_CERT_DATE_INVALID`.
    pub reason: &'a str,
    pub certificate: Option<&'a CertificateSummary>,
}

pub(super) fn view(view: &View<'_>, prompt: &Prompt, doubt: &Doubt<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let host = names::host_in(doubt.url).unwrap_or_else(|| words.ask_unknown_site().into_owned());
    let emblem = row()
        .square(56.0)
        .centered()
        .radius(28.0)
        .fill(colors.danger.alpha(0.14))
        .decorative()
        .child(icon("lock-open").square(28.0).color(colors.danger));
    let title = text(words.certificate_title())
        .font(21.0, 28.0)
        .weight(600)
        .color(colors.text)
        .heading(1);
    let risk = lettering::body(tokens, words.certificate_risk(&host));
    let safe = button(tokens, ButtonLook::Primary, words.certificate_go_back())
        .on_click(answer(prompt.id, Answer::Refuse))
        .autofocus();
    let last_day = doubt.certificate.map(|c| last_day(view, c));
    let details = Details::new(view, prompt, doubt, last_day);
    let details = button(tokens, ButtonLook::Quiet, words.certificate_details())
        .popup(move || details.build());
    let sheet = column()
        .max_width(460.0)
        .margin(Length::Auto)
        .gap(10.0)
        .child(emblem.margin_bottom(8.0))
        .child(title)
        .child(risk)
        .child(lettering::muted(tokens, reason(view, doubt)))
        .child(
            row()
                .wrap()
                .gap(8.0)
                .margin_top(12.0)
                .children([safe, details]),
        );
    column()
        .absolute()
        .inset(0.0)
        .role(Role::AlertDialog)
        .label(words.certificate_title())
        .on_escape(answer(prompt.id, Answer::Refuse))
        .scroll_y()
        .padding(24.0)
        .fill(colors.panel)
        .presence(Presence::fade(), motion::FADE)
        .child(sheet)
}

fn reason(view: &View<'_>, doubt: &Doubt<'_>) -> Cow<'static, str> {
    let words = view.words;
    match doubt.reason.trim_start_matches("ERR_") {
        "CERT_DATE_INVALID" => doubt
            .certificate
            .filter(|certificate| end(certificate) < view.now)
            .map_or_else(
                || words.certificate_out_of_date(),
                |certificate| words.certificate_expired(&last_day(view, certificate)),
            ),
        "CERT_AUTHORITY_INVALID" | "CERT_UNABLE_TO_CHECK_REVOCATION" => {
            words.certificate_unknown_issuer()
        }
        "CERT_COMMON_NAME_INVALID" => words.certificate_other_site(),
        "CERT_REVOKED" => words.certificate_revoked(),
        "CERT_WEAK_SIGNATURE_ALGORITHM" | "CERT_WEAK_KEY" => words.certificate_weak(),
        _ => words.certificate_other(),
    }
}

fn last_day(view: &View<'_>, certificate: &CertificateSummary) -> String {
    let date = CivilDate::at(end(certificate), view.utc_offset_minutes);
    view.words.full_date(date)
}

const fn end(certificate: &CertificateSummary) -> Timestamp {
    Timestamp(certificate.valid_until.saturating_mul(SECOND))
}
