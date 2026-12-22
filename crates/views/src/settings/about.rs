//! What Solstice is, whom it contacts, and the work of others it stands on.

use super::parts::{Group, Words, line, page, words};
use crate::Element;
use crate::library::parts::{INDENT, detail, focus_ring, site_name, styled};
use crate::look::opaque;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::page::Disposition;
use solstice_domain::theme::brand;
use solstice_ui::controls::TypeStyle;
use solstice_ui::prelude::*;

/// Where the lists of trackers come from.
const LISTS: &str = "https://easylist.to/";

pub(super) fn view(view: &View<'_>) -> Element {
    let texts = view.words;
    let contacts = Group::new(texts.settings_contacts())
        .hint(texts.settings_contacts_hint())
        .rows(contacts(view));
    let credits = Group::new(texts.settings_made_with())
        .hint(texts.settings_made_with_hint())
        .rows(credits(view));
    page(
        view,
        SettingsSection::About,
        Vec::new(),
        [
            identity(view),
            contacts.element(view),
            credits.element(view),
        ],
    )
}

fn identity(view: &View<'_>) -> Element {
    const NAME: TypeStyle = TypeStyle {
        size: 22.0,
        line_height: 28.0,
        weight: 650,
    };
    let (tokens, texts) = (view.tokens(), view.words);
    let known = &view.state.environment;
    let versions = row()
        .wrap()
        .gap_x(6.0)
        .child(detail(tokens, texts.settings_version(&known.version)))
        .child(detail(tokens, "·").decorative())
        .child(detail(
            tokens,
            texts.settings_engine_version(&known.engine_version),
        ));
    let told = column()
        .basis(150.0)
        .grow(1.0)
        .min_width(0.0)
        .gap(1.0)
        // The name of the browser is the same everywhere.
        .child(styled(text("Solstice"), NAME, tokens.colors.text).heading(2))
        .child(versions)
        .child(detail(tokens, texts.settings_no_account()));
    row()
        .wrap()
        .gap(22.0)
        .padding_left(INDENT)
        .padding_y(6.0)
        .child(mark(view))
        .child(told)
}

/// A disc resting on the longest and the shortest day.
fn mark(view: &View<'_>) -> Element {
    let ink = view.tokens().colors.text;
    let [dawn, ember] = [brand::DAWN, brand::EMBER].map(opaque);
    let day = |width: f32, share: f32| {
        let bar = row().size(width, 7.0).radius(3.5);
        bar.fill(ink.alpha(share))
    };
    let sun = row()
        .square(30.0)
        .radius(15.0)
        .fill(linear_gradient(180.0, [(0.0, dawn), (1.0, ember)]))
        .shadow(Shadow {
            color: ember.alpha(0.4),
            blur: 22.0,
            spread: 0.0,
            offset: [0.0, 2.0],
        });
    column()
        .shrink(0.0)
        .align(Align::Center)
        .gap(6.0)
        .decorative()
        .child(sun)
        .child(day(58.0, 0.85))
        .child(day(30.0, 0.55))
}

/// Everything but the sites the user opens.
fn contacts(view: &View<'_>) -> Vec<Element> {
    let texts = view.words;
    let settings = &view.state.settings;
    let mut rows = Vec::new();
    let engine = settings.default_engine();
    if let Some(address) = engine.and_then(|engine| engine.suggest_url.as_deref()) {
        rows.push(contact(
            view,
            site_name(address).into(),
            texts.settings_contact_engine_hint(),
            settings.search_suggestions,
            Some(SettingsSection::Search),
        ));
    }
    rows.push(contact(
        view,
        site_name(LISTS).into(),
        texts.settings_contact_lists_hint(),
        settings.block_trackers,
        Some(SettingsSection::Privacy),
    ));
    let mut folders = view.state.workspace.folders();
    rows.push(contact(
        view,
        texts.settings_contact_feeds(),
        texts.settings_contact_feeds_hint(),
        folders.any(|folder| folder.feed.is_some()),
        None,
    ));
    rows.push(contact(
        view,
        texts.settings_contact_icons(),
        texts.settings_contact_icons_hint(),
        true,
        None,
    ));
    rows
}

/// `change` is the section where this can be turned on and off.
fn contact(
    view: &View<'_>,
    whom: Words,
    why: Words,
    on: bool,
    change: Option<SettingsSection>,
) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let (light, state) = if on {
        (colors.success, view.words.settings_contact_on())
    } else {
        (
            colors.text_muted.alpha(0.5),
            view.words.settings_contact_off(),
        )
    };
    let lamp = row().square(7.0).radius(3.5).fill(light).decorative();
    let told = row()
        .shrink(0.0)
        .gap(7.0)
        .child(lamp)
        .child(detail(tokens, state.clone()));
    let row = line()
        .gap_x(12.0)
        .child(words(tokens, whom.clone(), Some(why.clone())).fill_space())
        .child(told);
    match change {
        Some(section) => {
            let row = row.role(Role::Button).label(whom).value(state);
            pressable(view, row, SettingsCommand::Open(section).into())
                .description(why)
                .child(sign(view, "chevron-right"))
        }
        // As far from the edge as those that lead somewhere.
        None => row.child(row_end()),
    }
}

fn row_end() -> Element {
    row().square(16.0).shrink(0.0)
}

fn sign(view: &View<'_>, name: &'static str) -> Element {
    icon(name)
        .square(16.0)
        .shrink(0.0)
        .color(view.tokens().colors.text_muted)
        .decorative()
}

fn pressable(view: &View<'_>, row: Element, command: Command) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let row = row
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .when_pressed(move |s| s.fill(colors.pressed))
        .on_click(command);
    focus_ring(tokens, row)
}

fn credits(view: &View<'_>) -> Vec<Element> {
    let texts = view.words;
    let credit = |name: &'static str, what, licence, site: &str| {
        let open = TabCommand::Open {
            url: site.into(),
            disposition: Disposition::NewTab,
        };
        let row = line()
            .gap_x(12.0)
            .role(Role::Link)
            .label(name)
            .child(words(view.tokens(), name.into(), Some(what)).fill_space())
            .child(detail(view.tokens(), licence).shrink(0.0));
        pressable(view, row, open.into()).child(sign(view, "arrow-up-right"))
    };
    vec![
        credit(
            "Chromium",
            texts.settings_credit_chromium(),
            texts.settings_licence_bsd(),
            "https://www.chromium.org/",
        ),
        credit(
            "Chromium Embedded Framework",
            texts.settings_credit_cef(),
            texts.settings_licence_bsd(),
            "https://github.com/chromiumembedded/cef",
        ),
        credit(
            "adblock-rust",
            texts.settings_credit_adblock(),
            texts.settings_licence_mpl(),
            "https://github.com/brave/adblock-rust",
        ),
        credit(
            "EasyList, EasyPrivacy",
            texts.settings_credit_lists(),
            texts.settings_licence_lists(),
            LISTS,
        ),
        credit(
            "Geist",
            texts.settings_credit_font(),
            texts.settings_licence_font(),
            "https://vercel.com/font",
        ),
        credit(
            "SQLite",
            texts.settings_credit_database(),
            texts.settings_licence_public_domain(),
            "https://www.sqlite.org/",
        ),
        credit(
            "wgpu, winit, cosmic-text, taffy, AccessKit…",
            texts.settings_credit_libraries(),
            texts.settings_licence_mit_apache(),
            "https://lib.rs/",
        ),
    ]
}
