//! What the user made disappear from the site.

use crate::Element;
use crate::view::View;
use solstice_application::features::tweaks::{TweakCommand, TweakEditor};
use solstice_domain::tweaks::Tweak;
use solstice_ui::controls::{ButtonLook, button, icon_button, with_icon};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>, editor: &TweakEditor, tweak: &Tweak) -> Element {
    let top = if editor.picking {
        picking(view)
    } else {
        invitation(view)
    };
    let list = tweak.hidden.iter().map(|selector| hidden(view, selector));
    let empty = (tweak.hidden.is_empty() && !editor.picking).then(|| nothing(view));
    column()
        .padding_x(16.0)
        .child(top)
        .children(empty)
        .child(
            column()
                .role(Role::List)
                .label(view.words.tweak_hidden())
                .scroll_y()
                .fill_space()
                .min_height(0.0)
                .margin_x(-8.0)
                .padding_y(8.0)
                .children(list),
        )
}

fn invitation(view: &View<'_>) -> Element {
    let tokens = view.tokens();
    let button = button(tokens, ButtonLook::Primary, view.words.hide_an_element());
    with_icon(tokens, button, "target")
        .key("pick")
        .on_click(TweakCommand::StartPicking.into())
        .enter(Presence::fade(), motion::FADE)
}

/// The pointer is in the page: the panel says what to do there, and how to stop.
fn picking(view: &View<'_>) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let title = row()
        .gap(8.0)
        .child(
            icon("target")
                .square(18.0)
                .shrink(0.0)
                .color(colors.accent)
                .decorative(),
        )
        .child(text(view.words.picking_title()).weight(600));
    let done = button(tokens, ButtonLook::Plain, view.words.picking_done())
        .align_self(Align::End)
        .margin_top(4.0)
        .autofocus()
        .on_click(TweakCommand::StopPicking.into());
    column()
        .key("picking")
        .live()
        .shrink(0.0)
        .gap(6.0)
        .padding(12.0)
        .radius(10.0)
        .fill(colors.surface)
        .border(1.5, colors.accent)
        .on_escape(TweakCommand::StopPicking.into())
        .enter(Presence::fade().scale(0.97), motion::PANELS)
        .child(title)
        .child(text(view.words.picking_hint()).color(colors.text_muted))
        .child(done)
}

fn hidden(view: &View<'_>, selector: &str) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    row()
        .key(("hidden", selector.to_owned()))
        .role(Role::ListItem)
        .height(34.0)
        .shrink(0.0)
        .gap(8.0)
        .padding_left(8.0)
        .padding_right(2.0)
        .radius(9.0)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .glide(motion::ROWS)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .child(
            icon("eye-off")
                .square(16.0)
                .shrink(0.0)
                .color(colors.text_muted)
                .decorative(),
        )
        .child(
            text(selector.to_owned())
                .mono()
                .font(12.0, 18.0)
                .truncate_middle()
                .fill_space()
                .min_width(0.0)
                .tooltip(selector.to_owned()),
        )
        .child(
            icon_button(tokens, "eye", view.words.show_again())
                .description(selector.to_owned())
                .on_click(TweakCommand::Unhide(selector.to_owned()).into()),
        )
}

fn nothing(view: &View<'_>) -> Element {
    let colors = view.tokens().colors;
    column()
        .key("nothing")
        .shrink(0.0)
        .align(Align::Center)
        .gap(4.0)
        .padding_x(16.0)
        .padding_top(48.0)
        .text_align(TextAlign::Center)
        .child(
            icon("eye-off")
                .square(28.0)
                .color(colors.text_disabled)
                .margin_bottom(8.0)
                .decorative(),
        )
        .child(text(view.words.nothing_hidden()).weight(600))
        .child(text(view.words.nothing_hidden_hint()).color(colors.text_muted))
}
