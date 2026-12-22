//! The recent tabs, while a key is held: each with a live picture of its page.

use crate::Element;
use crate::stage::{lettering, names};
use crate::view::View;
use solstice_application::features::switcher::{Switcher, SwitcherCommand};
use solstice_domain::ids::TabId;
use solstice_ui::controls::panel;
use solstice_ui::motion;
use solstice_ui::prelude::*;

const COLUMNS: usize = 5;
/// Two rows at a time: more would be a page to read, not a glance.
const AT_ONCE: usize = 2 * COLUMNS;
const PICTURE: [f32; 2] = [164.0, 104.0];
const INSET: f32 = 8.0;
const GAP: f32 = 6.0;

pub(crate) fn view(view: &View<'_>, switcher: &Switcher) -> Element {
    let first = switcher.selected / AT_ONCE * AT_ONCE;
    let tabs = switcher.tabs.iter().enumerate().skip(first).take(AT_ONCE);
    let cards = tabs.map(|(index, tab)| {
        let position = (index + 1, switcher.tabs.len());
        card(view, *tab, index == switcher.selected, position)
    });
    let count = switcher.tabs.len().saturating_sub(first).min(COLUMNS);
    let step = PICTURE[0] + 2.0 * INSET + GAP;
    let grid = row()
        .wrap()
        .gap(GAP)
        .justify(Justify::Center)
        .max_width(step * COLUMNS as f32)
        .children(cards);
    let board = panel(view.tokens())
        .key("switcher")
        .role(Role::ListBox)
        .label(view.words.switcher_title())
        .padding(12.0)
        .radius(18.0)
        .min_width(step * count as f32 - GAP + 24.0)
        .max_width(percent(100.0))
        .focusable()
        .autofocus()
        .on_escape(SwitcherCommand::Cancel.into())
        .on_press_outside(SwitcherCommand::Cancel.into())
        .on_key(Key::ArrowRight, SwitcherCommand::Next.into())
        .on_key(Key::ArrowLeft, SwitcherCommand::Previous.into())
        .on_key(Key::Enter, SwitcherCommand::Commit.into())
        .presence(Presence::fade().scale(0.95).with_parent(), motion::PANELS)
        .child(grid);
    column()
        .key("switcher-ground")
        .absolute()
        .inset(0.0)
        .centered()
        .padding(24.0)
        .presence(Presence::fade(), motion::FADE)
        .child(board)
}

fn card(view: &View<'_>, tab: TabId, chosen: bool, position: (usize, usize)) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let title = names::title_of(view, tab);
    let ink = if chosen {
        colors.text
    } else {
        colors.text_muted
    };
    let caption = lettering::written(title.clone(), tokens.fonts.body, ink);
    let caption = row()
        .gap(7.0)
        .padding_x(2.0)
        .child(names::favicon(view, tab, 16.0))
        .child(caption.truncate().fill_space());
    column()
        .key(("tab", tab.0))
        .role(Role::ListBoxOption)
        .label(title)
        .position(position.0, position.1)
        .selected(chosen)
        .active(chosen)
        .width(PICTURE[0] + 2.0 * INSET)
        .padding(INSET)
        .gap(7.0)
        .radius(12.0)
        .transition(motion::ROWS)
        .when_hovered(|s| s.fill(colors.hover))
        .when_selected(|s| s.fill(colors.surface).border(2.0, colors.accent))
        .on_click(SwitcherCommand::Choose(tab).into())
        .child(glimpse(view, tab, chosen))
        .child(caption)
}

/// The page as it is now. Its icon shows through while there is no picture yet.
fn glimpse(view: &View<'_>, tab: TabId, chosen: bool) -> Element {
    let colors = view.tokens().colors;
    let [width, height] = PICTURE;
    let live = view.state.internal_page(tab).is_none() && view.state.page(tab).is_some();
    let page = live.then(|| {
        let shown = picture(TextureId::Page(tab.0)).crop(top_of_page(view));
        shown.absolute().inset(0.0).decorative()
    });
    let lift = if chosen { -3.0 } else { 0.0 };
    row()
        .size(width, height)
        .centered()
        .radius(8.0)
        .clip()
        .fill(colors.panel)
        .shadow(Shadow {
            color: colors.shadow,
            blur: if chosen { 18.0 } else { 8.0 },
            spread: -2.0,
            offset: [0.0, if chosen { 8.0 } else { 3.0 }],
        })
        .offset(0.0, lift)
        .transition(motion::ROWS)
        .child(names::favicon(view, tab, 30.0))
        .children(page)
}

/// The part of a page as large as the card that has the proportions of a picture.
fn top_of_page(view: &View<'_>) -> Rect {
    let card = view.layout.card;
    let [width, height] = PICTURE;
    let ratio = (card.width / card.height.max(1.0)) / (width / height);
    if ratio <= 1.0 {
        Rect::new(0.0, 0.0, 1.0, ratio.max(0.01))
    } else {
        Rect::new(0.5 - 0.5 / ratio, 0.0, 1.0 / ratio, 1.0)
    }
}
