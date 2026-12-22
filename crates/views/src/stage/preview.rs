//! A page floating over the card, which steps back.

use super::{frames, lettering, names, pane};
use crate::Element;
use crate::view::View;
use solstice_application::features::preview::{Preview, PreviewCommand};
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::workspace::{MAX_PANES, SplitSide};
use solstice_ui::controls::{icon_button, panel};
use solstice_ui::motion;
use solstice_ui::prelude::*;

/// Between the page and what goes around it.
const AWAY: f32 = 8.0;
const CONTROLS: f32 = 38.0;
const CAPTION: f32 = 22.0;

/// Over the page that steps back. It leaves the presses to what is above and below.
pub(super) fn veil(view: &View<'_>) -> Element {
    row()
        .key("veil")
        .absolute()
        .inset(0.0)
        .fill(view.tokens().colors.scrim)
        .ignore_pointer()
        .presence(Presence::fade(), motion::FADE)
}

pub(super) fn view(view: &View<'_>, preview: &Preview) -> [Element; 2] {
    let area = view.state.preview_rect(view.window);
    let tab = preview.tab;
    let around = row()
        .key("around-preview")
        .on_press(PreviewCommand::Close.into());
    let sheet = pane::sheet(view, tab, area.width, true)
        .key((crate::PANE_KEY, tab.0))
        .full()
        .shadow(Shadow {
            color: view.tokens().colors.shadow,
            blur: 40.0,
            spread: 0.0,
            offset: [0.0, 14.0],
        });
    let window = column()
        .key(("preview", tab.0))
        .role(Role::Dialog)
        .label(view.words.preview_named(&names::title_of(view, tab)))
        .on_escape(PreviewCommand::Close.into())
        .presence(Presence::fade().scale(0.88), motion::PANELS)
        .child(sheet)
        .child(caption(view, tab, area))
        .child(controls(view, area));
    [
        frames::placed(around, view.layout.card),
        frames::placed(window, area),
    ]
}

/// Which site this is, above the page rather than in it.
fn caption(view: &View<'_>, tab: TabId, area: Area) -> Element {
    let tokens = view.tokens();
    let title = lettering::body(tokens, names::title_of(view, tab)).weight(500);
    let named = names::is_titled(view, tab);
    let site = names::site_of(view, tab).filter(|_| named).map(|site| {
        let site = lettering::muted(tokens, site).truncate_start();
        site.shrink(0.0).max_width(220.0)
    });
    let caption = panel(tokens)
        .direction(Direction::Row)
        .align(Align::Center)
        .height(CAPTION)
        .max_width(percent(80.0))
        .radius(CAPTION / 2.0)
        .padding_x(9.0)
        .gap(6.0)
        .child(names::favicon(view, tab, 14.0))
        .child(title.truncate().min_width(0.0))
        .children(site);
    let above = area.y - view.layout.card.y;
    let top = if above >= CAPTION + 2.0 {
        -(above + CAPTION) / 2.0
    } else {
        4.0
    };
    row()
        .absolute()
        .top(top)
        .left(0.0)
        .right(0.0)
        .justify(Justify::Center)
        .child(caption)
}

/// Beside the page when there is room, over its corner otherwise.
fn controls(view: &View<'_>, area: Area) -> Element {
    let words = view.words;
    let beside = view.layout.card.right() - area.right() >= CONTROLS + AWAY;
    let right = if beside { -(CONTROLS + AWAY) } else { AWAY };
    let control = |icon, label, command: PreviewCommand| {
        icon_button(view.tokens(), icon, label).on_click(command.into())
    };
    let full = view.layout.panes.len() >= MAX_PANES;
    let splits = view.window.kind != WindowKind::Mini && !full;
    let split = PreviewCommand::KeepInSplit(SplitSide::Right);
    panel(view.tokens())
        .role(Role::Toolbar)
        .label(words.preview_controls())
        .absolute()
        .top(if beside { 0.0 } else { AWAY })
        .right(right)
        .width(CONTROLS)
        .padding(4.0)
        .gap(2.0)
        .child(control("close", words.preview_close(), PreviewCommand::Close).key("preview-close"))
        .child(control(
            "maximize",
            words.preview_keep(),
            PreviewCommand::Keep,
        ))
        .children(splits.then(|| control("split-right", words.preview_split(), split)))
}
