//! What a pane shows when its page is not there: put aside, in another window, unreachable, or
//! gone.

use super::{lettering, trouble};
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::TabId;
use solstice_ui::controls::{ButtonLook, button};
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// A few words in the middle of a pane, and what to do about it.
pub(super) struct Notice {
    pub icon: &'static str,
    pub title: Cow<'static, str>,
    pub hint: Cow<'static, str>,
    /// For who can make something of it.
    pub code: Option<String>,
}

/// `None` when the live page can be shown.
pub(super) fn instead_of(view: &View<'_>, tab: TabId) -> Option<Element> {
    let elsewhere = view.state.shown_in(tab);
    if let Some(other) = elsewhere.filter(|window| *window != view.window.id) {
        let words = view.words;
        let notice = Notice {
            icon: "window",
            title: words.tab_elsewhere(),
            hint: words.tab_elsewhere_hint(),
            code: None,
        };
        let here = WindowCommand::Focus(view.window.id);
        let there = action(view, ButtonLook::Quiet, words.tab_go_there());
        let actions = [
            action(view, ButtonLook::Primary, words.tab_bring_here()).on_click(here.into()),
            there.on_click(WindowCommand::Focus(other).into()),
        ];
        return Some(show(view, "elsewhere", notice, actions));
    }
    let Some(live) = view.state.page(tab) else {
        return Some(asleep(view, tab));
    };
    let retry = Command::Page(
        tab,
        PageCommand::Reload {
            ignore_cache: false,
        },
    );
    let retry = action(view, ButtonLook::Primary, view.words.page_try_again()).on_click(retry);
    if live.page.crashed {
        let notice = Notice {
            icon: "bolt",
            title: view.words.page_crashed(),
            hint: view.words.page_crashed_hint(),
            code: None,
        };
        return Some(show(view, "crashed", notice, [retry]));
    }
    let error = live.page.error.as_ref()?;
    Some(show(
        view,
        "error",
        trouble::explain(view.words, error),
        [retry],
    ))
}

fn asleep(view: &View<'_>, tab: TabId) -> Element {
    let notice = Notice {
        icon: "moon",
        title: view.words.tab_asleep(),
        hint: view.words.tab_asleep_hint(),
        code: None,
    };
    let wake = action(view, ButtonLook::Primary, view.words.tab_wake());
    let wake = wake.on_click(TabCommand::Activate(tab.into()).into());
    show(view, "asleep", notice, [wake])
}

fn action(view: &View<'_>, look: ButtonLook, words: Cow<'static, str>) -> Element {
    button(&view.look.on_panel(), look, words)
}

fn show(
    view: &View<'_>,
    key: &'static str,
    notice: Notice,
    actions: impl IntoIterator<Item = Element>,
) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let emblem = row()
        .square(56.0)
        .centered()
        .radius(28.0)
        .fill(colors.surface)
        .decorative()
        .child(icon(notice.icon).square(26.0).color(colors.text_muted));
    let title = text(notice.title)
        .font(19.0, 26.0)
        .weight(600)
        .color(colors.text)
        .text_align(TextAlign::Center)
        .heading(1);
    let hint = lettering::muted(tokens, notice.hint).text_align(TextAlign::Center);
    let code = notice.code.map(|code| {
        let code = lettering::code(tokens, code).text_align(TextAlign::Center);
        code.opacity(0.75).margin_top(4.0)
    });
    let actions = row()
        .wrap()
        .gap(8.0)
        .justify(Justify::Center)
        .children(actions);
    let sheet = column()
        .align(Align::Center)
        .max_width(400.0)
        .margin(Length::Auto)
        .padding_y(24.0)
        .gap(6.0)
        .child(emblem.margin_bottom(10.0))
        .child(title)
        .child(hint)
        .child(actions.margin_top(14.0))
        .children(code);
    column().key(key).scroll_y().padding_x(24.0).child(sheet)
}
