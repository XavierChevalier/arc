//! The editor of tweaks, beside the page.

mod code;
mod frame;
mod hidden;
mod import;
mod look;

pub(crate) use frame::delete_button;
pub(crate) use import::import_question;

use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::tweaks::{TweakCommand, TweakEditor, TweakPanel};
use solstice_domain::tweaks::Tweak;
use solstice_ui::prelude::*;

pub(crate) fn view(view: &View<'_>, editor: &TweakEditor) -> Element {
    let (Some(place), Some(tweak)) = (view.layout.side_panel, view.state.tweak(editor.tweak))
    else {
        return column();
    };
    // It comes from its own side of the window.
    let side = if place.x > view.layout.card.x {
        24.0
    } else {
        -24.0
    };
    let content = match editor.panel {
        TweakPanel::Look => look::view(view, tweak).key("look"),
        TweakPanel::Hidden => hidden::view(view, editor, tweak).key("hidden"),
        TweakPanel::Code => code::view(view, editor, tweak).key("code"),
    };
    let colors = view.tokens().colors;
    column()
        .key(("tweak-editor", editor.tweak.0))
        .role(Role::Complementary)
        .label(view.words.tweak_editor())
        .absolute()
        .left(place.x)
        .top(place.y)
        .size(place.width, place.height)
        .radius(view.layout.card_radius)
        .fill(colors.panel)
        .border(1.0, colors.separator)
        .color(colors.text)
        .font(13.0, 18.0)
        .clip()
        .presence(Presence::fade().slide(side, 0.0), motion::PANELS)
        .child(frame::header(view, editor, tweak))
        .child(
            content
                .fill_space()
                .min_height(0.0)
                .opacity(if tweak.enabled { 1.0 } else { 0.5 })
                .enter(Presence::fade().slide(0.0, 6.0), motion::ROWS)
                .transition_of([Property::Opacity], motion::TOUCH),
        )
        .child(frame::footer(view, tweak))
}

/// The command that changes one thing in a tweak.
fn with(tweak: &Tweak, change: impl FnOnce(&mut Tweak)) -> Command {
    let mut changed = tweak.clone();
    change(&mut changed);
    TweakCommand::Update(Box::new(changed)).into()
}
