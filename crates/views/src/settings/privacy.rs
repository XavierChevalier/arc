//! What sites may learn, and what to forget about the past.

use super::parts::{Group, Words, change, line, page, switch_row};
use super::{clearing, permissions};
use crate::Element;
use crate::library::parts::{SiteIcon, body, detail};
use crate::view::View;
use solstice_application::features::settings::{SettingsCommand, SiteForm};
use solstice_application::internal_page::SettingsSection;
use solstice_domain::web_address::display_host;
use solstice_ui::controls::{ButtonLook, button, icon_button, text_input, with_problem};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let blocks = view.state.settings.block_trackers;
    let groups = [
        Some(on_sites(view).element(view).key("on-sites")),
        // Everything passes when nothing is blocked: exceptions would say nothing.
        blocks.then(|| {
            let group = exceptions(view).element(view).key("exceptions");
            group.presence(Presence::fade().collapse(), motion::ROWS)
        }),
        Some(permissions::group(view).key("permissions")),
        Some(clearing::group(view).element(view).key("clearing")),
    ];
    page(
        view,
        SettingsSection::Privacy,
        Vec::new(),
        groups.into_iter().flatten(),
    )
}

pub(super) fn on_sites(view: &View<'_>) -> Group {
    let words = view.words;
    let settings = &view.state.settings;
    Group::new(words.settings_on_sites())
        .row(switch_row(
            view,
            words.settings_trackers(),
            words.settings_trackers_hint(),
            settings.block_trackers,
            change(view, |s| s.block_trackers = !s.block_trackers),
        ))
        .row(switch_row(
            view,
            words.settings_cookies(),
            words.settings_cookies_hint(),
            settings.block_third_party_cookies,
            change(view, |s| {
                s.block_third_party_cookies = !s.block_third_party_cookies;
            }),
        ))
        .row(switch_row(
            view,
            words.settings_https(),
            words.settings_https_hint(),
            settings.https_first,
            change(view, |s| s.https_first = !s.https_first),
        ))
        .row(switch_row(
            view,
            words.settings_gpc(),
            words.settings_gpc_hint(),
            settings.global_privacy_control,
            change(view, |s| {
                s.global_privacy_control = !s.global_privacy_control;
            }),
        ))
}

fn exceptions(view: &View<'_>) -> Group {
    let words = view.words;
    let sites = view.state.settings.tracker_exceptions.iter();
    Group::new(words.settings_exceptions())
        .hint(words.settings_exceptions_hint())
        .row(new_exception(view, &view.state.settings_form.exception))
        .rows(sites.map(|site| exception(view, site)))
}

fn new_exception(view: &View<'_>, form: &SiteForm) -> Element {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let input = text_field(form.text.clone())
        .placeholder("example.com")
        .on_change(|text| SettingsCommand::DraftException(text).into())
        .on_submit(|_| SettingsCommand::AddException.into());
    let input = text_input(tokens, words.settings_exception_site(), input);
    let problem: Option<Words> = form.refused.then(|| words.settings_not_a_site());
    let add = button(tokens, ButtonLook::Plain, words.settings_add())
        .height(32.0)
        .on_click(SettingsCommand::AddException.into())
        .disabled(form.text.trim().is_empty());
    line()
        .key("new")
        .align(Align::Start)
        .gap_x(8.0)
        .child(with_problem(tokens, input, problem).fill_space())
        .child(add)
}

fn exception(view: &View<'_>, site: &str) -> Element {
    let tokens = &view.look.on_panel();
    let name = display_host(site);
    let block = icon_button(tokens, "close", view.words.settings_block_again(&name));
    let without = change(view, |s| s.tracker_exceptions.retain(|other| other != site));
    line()
        .key(("site", site.to_owned()))
        .min_height(42.0)
        .padding_y(5.0)
        .gap_x(10.0)
        .child(SiteIcon::new(view, None, &format!("https://{site}")).element(20.0))
        .child(body(tokens, name).truncate().fill_space())
        .child(block.on_click(without))
        .presence(Presence::fade().collapse(), motion::ROWS)
}

/// A remark in the place of a row.
pub(super) fn remark(view: &View<'_>, words: Words) -> Element {
    line().child(detail(view.tokens(), words).fill_space())
}
