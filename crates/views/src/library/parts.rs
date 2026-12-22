//! Pieces shared by the pages that list things.

use crate::Element;
use crate::images::ImageKey;
use crate::sidebar::face::icon_of_own_page;
use crate::view::View;
use solstice_application::Command;
use solstice_application::internal_page::InternalPage;
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::Platform;
use solstice_domain::web_address::{address_for_editing, brief_address, display_host, host_of};
use solstice_ui::controls::{Tokens, TypeStyle, icon_button, text_input};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Words = Cow<'static, str>;

/// Lines longer than this are hard to follow.
pub(crate) const MEASURE: f32 = 780.0;
/// Between the edge of a page and what it says.
pub(crate) const MARGIN: f32 = 28.0;

/// Margins are better given to the words under this width.
const NARROWEST: f32 = 168.0;

/// Between the edge of a row, seen when the pointer is on it, and what it says.
pub(crate) const INDENT: f32 = 10.0;

const SMALL: TypeStyle = TypeStyle {
    size: 12.0,
    line_height: 16.0,
    weight: 400,
};
const HEADLINE: TypeStyle = TypeStyle {
    size: 20.0,
    // As high as the tools beside it.
    line_height: 32.0,
    weight: 600,
};

pub(crate) fn styled(element: Element, style: TypeStyle, color: Color) -> Element {
    element
        .font(style.size, style.line_height)
        .weight(style.weight)
        .color(color)
}

/// What matters most in a row.
pub(crate) fn body(tokens: &Tokens, words: impl Into<Words>) -> Element {
    styled(text(words), tokens.fonts.body, tokens.colors.text)
}

/// What completes it.
pub(crate) fn detail(tokens: &Tokens, words: impl Into<Words>) -> Element {
    styled(text(words), SMALL, tokens.colors.text_muted)
}

/// The name of a group of rows.
pub(crate) fn heading(tokens: &Tokens, words: impl Into<Words>) -> Element {
    styled(text(words), tokens.fonts.label, tokens.colors.text_muted).heading(2)
}

/// The ring around what has the keyboard.
pub(crate) fn focus_ring(tokens: &Tokens, element: Element) -> Element {
    let (width, color) = (tokens.shapes.focus_ring, tokens.colors.accent);
    element.when_focus_visible(move |s| s.border(width, color))
}

/// Only there while the pointer is on the row, or for the keyboard.
pub(crate) fn on_demand(tokens: &Tokens, control: Element) -> Element {
    let panel = tokens.colors.panel;
    control
        .opacity(0.0)
        .when_group_hovered(|s| s.opacity(1.0))
        .when_hovered(|s| s.opacity(1.0))
        // Opaque: it may cover what gives way to the pointer only.
        .when_focus_visible(|s| s.opacity(1.0).fill(panel))
        .when_open(|s| s.opacity(1.0))
}

/// The other way round: leaves its place to the controls of the row.
pub(crate) fn at_rest(note: Element) -> Element {
    note.transition(motion::TOUCH)
        .when_group_hovered(|s| s.opacity(0.0))
}

/// In the middle of the page, never wider than [`MEASURE`]. In a narrow pane, the margins give way
/// before the words do.
pub(crate) fn measured(content: Element) -> Element {
    let margin = || row().width(MARGIN).min_width(MARGIN / 4.0).shrink(1.0);
    row()
        .full_width()
        .justify(Justify::Center)
        .child(margin())
        .child(content.fill_space().min_width(NARROWEST).max_width(MEASURE))
        .child(margin())
}

/// A page of the library: its name and its tools stay, `content` takes the rest.
pub(crate) fn page(
    view: &View<'_>,
    title: impl Into<Words>,
    tools: Vec<Element>,
    content: Element,
) -> Element {
    let tokens = view.tokens();
    let title = styled(text(title), HEADLINE, tokens.colors.text)
        .heading(1)
        .truncate()
        .min_width(0.0)
        .padding_left(INDENT)
        .margin_right(16.0);
    let bar = row()
        .wrap()
        .gap(8.0)
        .child(title)
        .child(spacer())
        .children(tools.into_iter().map(|tool| tool.max_width(percent(100.0))));
    column()
        .full()
        .child(
            measured(bar)
                .padding_top(24.0)
                .padding_bottom(12.0)
                .shrink(0.0),
        )
        .child(content.fill_space())
}

/// The place where the search is typed.
pub(crate) fn search_field(
    view: &View<'_>,
    label: impl Into<Words>,
    query: &str,
    search: impl Fn(String) -> Command + 'static,
) -> Element {
    let tokens = view.tokens();
    let label = label.into();
    let clear = (!query.is_empty()).then(|| {
        icon_button(tokens, "close", view.words.clear_library_search())
            .key("clear")
            .absolute()
            .right(4.0)
            .top(4.0)
            .size(24.0, 24.0)
            .radius(6.0)
            .on_click(search(String::new()))
            .presence(Presence::fade().scale(0.8), motion::TOUCH)
    });
    let field = text_field(query)
        .placeholder(label.clone())
        .on_cancel(search(String::new()))
        .on_change(search);
    row()
        .key("search")
        .width(260.0)
        .shrink(1.0)
        .child(
            text_input(tokens, label, field)
                .role(Role::SearchInput)
                .key("field")
                .fill_space()
                .padding_left(32.0)
                .padding_right(30.0),
        )
        .child(
            icon("search")
                .square(16.0)
                .color(tokens.colors.text_muted)
                .absolute()
                .left(10.0)
                .top(8.0)
                .ignore_pointer()
                .decorative(),
        )
        .children(clear)
}

/// Where there is nothing: a sun resting on the horizon, and a sentence.
pub(crate) fn empty(
    view: &View<'_>,
    name: &'static str,
    title: impl Into<Words>,
    sentence: impl Into<Words>,
) -> Element {
    const DISC: f32 = 72.0;
    let tokens = view.tokens();
    let colors = tokens.colors;
    let bar = |width: f32| {
        row()
            .size(width, 5.0)
            .radius(2.5)
            .fill(colors.separator)
            .decorative()
    };
    let disc = row()
        .square(DISC)
        .radius(DISC / 2.0)
        .centered()
        .fill(colors.surface)
        .border(1.0, colors.separator)
        .child(
            icon(name)
                .square(30.0)
                .color(colors.text_muted)
                .decorative(),
        );
    let picture = column()
        .align(Align::Center)
        .gap(7.0)
        .child(disc)
        .child(bar(112.0))
        .child(bar(52.0));
    let words = column()
        .align(Align::Center)
        .gap(6.0)
        .max_width(380.0)
        .child(styled(text(title), tokens.fonts.title, colors.text).text_align(TextAlign::Center))
        .child(
            styled(text(sentence), tokens.fonts.body, colors.text_muted)
                .text_align(TextAlign::Center),
        );
    column()
        .key("empty")
        .fill_space()
        .centered()
        .gap(22.0)
        .padding(MARGIN)
        .padding_bottom(96.0)
        .child(picture)
        .child(words)
        .enter(Presence::fade().slide(0.0, 10.0), motion::PANELS)
}

/// The same for a whole page: in the middle, or from the top when it is too short for that.
pub(crate) fn empty_page(
    view: &View<'_>,
    name: &'static str,
    title: Words,
    sentence: Words,
) -> Element {
    let nothing = empty(view, name, title, sentence);
    column()
        .key("nothing")
        .scroll_y()
        .child(nothing.basis(Length::Auto).shrink(0.0))
        .enter(Presence::fade().slide(0.0, 10.0), motion::PANELS)
}

/// The site of an address, as people say it. An address without a site is told whole.
pub(crate) fn site_name(address: &str) -> String {
    host_of(address).map_or_else(
        || brief_address(address).into_owned(),
        |host| display_host(&host),
    )
}

/// An origin, as short as can be without looking like another one: a port and a connection that
/// is not secure are told.
pub(crate) fn origin_name(origin: &str) -> String {
    if origin.starts_with("https://") {
        brief_address(origin).into_owned()
    } else {
        address_for_editing(origin)
    }
}

/// The icon of a site or, while there is none, the first letter of its name.
#[derive(Clone, Debug)]
pub(crate) struct SiteIcon {
    texture: Option<TextureId>,
    /// For a page of the browser itself.
    own: Option<&'static str>,
    letter: String,
    color: Color,
}

impl SiteIcon {
    pub(crate) fn new(view: &View<'_>, icon: Option<&str>, address: &str) -> Self {
        let known = icon.and_then(|url| view.images.picture(&ImageKey::Favicon(url.to_owned())));
        let site = site_name(address);
        let letter = site.chars().find(|letter| letter.is_alphanumeric());
        let colors = view.tokens().colors;
        let signals = [
            colors.accent,
            colors.info,
            colors.success,
            colors.warning,
            colors.danger,
        ];
        // Always the same colour for a site: it is recognised before it is read.
        let sum: usize = site.bytes().map(usize::from).sum();
        Self {
            texture: known.map(|picture| picture.texture),
            own: InternalPage::parse(address).as_ref().map(icon_of_own_page),
            letter: letter.map_or_else(|| "·".into(), |letter| letter.to_uppercase().collect()),
            color: signals[sum % signals.len()],
        }
    }

    pub(crate) fn element(&self, side: f32) -> Element {
        let tile = row()
            .square(side)
            .shrink(0.0)
            .radius(side * 0.28)
            .decorative();
        if let Some(texture) = self.texture {
            return tile.clip().child(picture(texture).square(side));
        }
        if let Some(name) = self.own {
            return tile.child(icon(name).square(side).color(self.color));
        }
        let size = (side * 0.56).round();
        tile.centered().fill(self.color.alpha(0.16)).child(
            text(self.letter.clone())
                .font(size, size + 2.0)
                .weight(700)
                .color(self.color),
        )
    }
}

/// Rows that belong together, on a surface of their own.
pub(crate) fn group(view: &View<'_>) -> Element {
    let tokens = view.tokens();
    column()
        .radius(tokens.shapes.panel_radius)
        .fill(tokens.colors.surface)
        .border(1.0, tokens.colors.separator)
}

/// How a link opens, given the keys held by the user.
pub(crate) const fn disposition(platform: Platform, held: Modifiers) -> Disposition {
    let aside = match platform {
        Platform::MacOs => held.meta,
        Platform::Linux => held.control,
    };
    match (aside, held.shift) {
        (true, _) => Disposition::BackgroundTab,
        (false, true) => Disposition::NewWindow,
        (false, false) => Disposition::NewTab,
    }
}

/// The width of the pane where a page of the browser is shown.
pub(crate) fn pane_width(view: &View<'_>, page: InternalPage) -> f32 {
    let tabs = view.state.active_panes(view.window);
    let shows = |tab: &solstice_domain::ids::TabId| view.state.internal_page(*tab) == Some(page);
    let pane = view
        .layout
        .panes
        .iter()
        .find(|pane| tabs.get(pane.index).is_some_and(shows));
    pane.map_or(0.0, |pane| pane.rect.width)
}
