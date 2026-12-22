//! What the sidebar shows of a tab: its picture, its title, and what it is up to.

use super::kit::Kit;
use crate::Element;
use crate::images::ImageKey;
use crate::view::View;
use solstice_application::internal_page::InternalPage;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::titles::tidy_title;
use solstice_domain::web_address::{brief_address, display_host, host_of};
use solstice_domain::workspace::Tab;
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    Crashed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sound {
    Heard,
    /// Whether the page makes any or not: it may at any time.
    Muted,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Emblem {
    Favicon(TextureId),
    /// A page of the browser itself.
    Icon(&'static str),
    /// The site has no picture, or not yet.
    Initial(char),
}

/// A tab as rows, pebbles and menus see it.
#[derive(Clone, Debug)]
pub(super) struct Face {
    pub tab: TabId,
    pub title: String,
    pub emblem: Emblem,
    /// On screen in this window, alone or in a split.
    pub shown: bool,
    pub loaded: bool,
    pub loading: bool,
    pub sound: Option<Sound>,
    pub trouble: Option<Trouble>,
    /// For a kept tab that wandered off: where it returns to.
    pub away_from: Option<String>,
}

impl Face {
    pub(super) fn of(view: &View<'_>, shown: &[TabId], id: TabId) -> Option<Self> {
        let tab = view.state.workspace_of(view.window).tab(id)?;
        let internal = InternalPage::parse(&tab.url);
        let page = view.state.page(id).map(|live| &live.page);
        let trouble = page.and_then(|page| match (page.crashed, page.is_broken()) {
            (true, _) => Some(Trouble::Crashed),
            (false, true) => Some(Trouble::Failed),
            _ => None,
        });
        let sound = page.and_then(|page| match (page.muted, page.audible) {
            (true, _) => Some(Sound::Muted),
            (false, true) => Some(Sound::Heard),
            _ => None,
        });
        let home = tab.home_url.as_deref();
        let home = home.filter(|_| tab.is_away_from_home());
        Some(Self {
            tab: id,
            title: title(view, tab, internal.is_some()),
            emblem: emblem(view, tab, internal),
            shown: shown.contains(&id),
            loaded: page.is_some() || internal.is_some(),
            loading: page.is_some_and(|page| page.loading),
            sound,
            trouble,
            away_from: home.map(|home| brief_address(home).into_owned()),
        })
    }

    pub(super) fn item(&self) -> ItemId {
        self.tab.into()
    }

    /// The picture of the site, in a square. A tab that sleeps is dimmed, as long as it can still
    /// be told from another: letters lose their ink and their ground, not their contrast.
    pub(super) fn picture(&self, tokens: &Tokens, side: f32) -> Element {
        let content = if self.loading {
            spinner(tokens, side)
        } else {
            drawing(tokens, self.emblem, side, self.loaded)
        };
        let is_photo = matches!(self.emblem, Emblem::Favicon(_));
        row()
            .square(side)
            .shrink(0.0)
            .centered()
            .opacity(if self.loaded || !is_photo { 1.0 } else { 0.55 })
            .when(!self.loaded, |square| {
                square.color(tokens.colors.text_muted)
            })
            .transition(motion::TOUCH)
            .child(content)
            .decorative()
    }

    /// What to say of the tab besides its title.
    pub(super) fn condition(&self, kit: &Kit) -> Option<String> {
        let words = kit.words;
        let condition = match self.trouble {
            Some(Trouble::Crashed) => words.sidebar_page_crashed(),
            Some(Trouble::Failed) => words.sidebar_page_failed(),
            None if self.loading => words.sidebar_loading(),
            None if !self.loaded => words.sidebar_asleep(),
            None => return None,
        };
        Some(condition.into_owned())
    }
}

fn title(view: &View<'_>, tab: &Tab, internal: bool) -> String {
    let written = |title: &str| !title.trim().is_empty();
    if let Some(chosen) = tab.custom_title.as_deref().filter(|title| written(title)) {
        return chosen.to_owned();
    }
    if !written(&tab.title) {
        return brief_address(&tab.url).into_owned();
    }
    if view.state.settings.tidy_tab_titles && !internal {
        tidy_title(&tab.title, &tab.url)
    } else {
        tab.title.clone()
    }
}

fn emblem(view: &View<'_>, tab: &Tab, internal: Option<InternalPage>) -> Emblem {
    if let Some(page) = internal {
        return Emblem::Icon(icon_of_own_page(&page));
    }
    let live = view.state.page(tab.id);
    let favicon = live.and_then(|live| live.favicon.as_ref());
    let favicon = favicon.or(tab.favicon.as_ref());
    let picture =
        favicon.and_then(|address| view.images.picture(&ImageKey::Favicon(address.clone())));
    if let Some(picture) = picture {
        return Emblem::Favicon(picture.texture);
    }
    initial(&tab.url).map_or(Emblem::Icon("globe"), Emblem::Initial)
}

pub(crate) const fn icon_of_own_page(page: &InternalPage) -> &'static str {
    match page {
        InternalPage::Welcome => "sun",
        InternalPage::Settings(_) => "settings",
        InternalPage::Library(_) => "library",
        InternalPage::Board(_) => "board",
        InternalPage::Note(_) => "note",
    }
}

/// The first letter of the name of a site.
fn initial(url: &str) -> Option<char> {
    let host = display_host(&host_of(url)?);
    let initial = host.chars().find(|c| c.is_alphanumeric())?;
    initial.to_uppercase().next()
}

/// What stands for a site without a picture, in the other places that show tabs.
pub(crate) fn initial_tile(tokens: &Tokens, url: &str, side: f32) -> Option<Element> {
    Some(drawing(tokens, Emblem::Initial(initial(url)?), side, true))
}

fn drawing(tokens: &Tokens, emblem: Emblem, side: f32, awake: bool) -> Element {
    match emblem {
        Emblem::Favicon(texture) => picture(texture).square(side).radius(side * 0.22),
        Emblem::Icon(name) => icon(name).square(side),
        Emblem::Initial(initial) => {
            let color = shade(tokens, initial);
            row()
                .square(side)
                .centered()
                .radius(side * 0.32)
                .fill(color.alpha(if awake { 0.24 } else { 0.1 }))
                .transition(motion::TOUCH)
                .child(
                    text(initial.to_string())
                        .font((side * 0.62).round(), side)
                        .weight(600)
                        .single_line(),
                )
        }
    }
}

/// Always the same colour for the same letter, so that rows are told apart at a glance.
fn shade(tokens: &Tokens, initial: char) -> Color {
    let colors = tokens.colors;
    let shades = [
        colors.info,
        colors.success,
        colors.warning,
        colors.danger,
        colors.text_muted,
    ];
    shades[initial as usize % shades.len()]
}

fn spinner(tokens: &Tokens, side: f32) -> Element {
    solstice_ui::controls::progress_ring(tokens, "", None)
        .square(side - 2.0)
        .decorative()
}
