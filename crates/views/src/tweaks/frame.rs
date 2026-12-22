//! What stays around the settings: which tweak it is, and what to do with the whole of it.

use super::with;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::tweaks::{TweakCommand, TweakEditor, TweakPanel};
use solstice_domain::tweaks::Tweak;
use solstice_ui::controls::{
    ButtonLook, MenuItem, Tokens, button, icon_button, menu, popover, segmented, separator, switch,
};
use solstice_ui::prelude::*;

pub(super) fn header(view: &View<'_>, editor: &TweakEditor, tweak: &Tweak) -> Element {
    let tokens = view.tokens();
    let words = view.words;
    let parts = [
        (words.tweak_look(), TweakPanel::Look),
        (words.tweak_hidden(), TweakPanel::Hidden),
        (words.tweak_code(), TweakPanel::Code),
    ];
    let shown = parts.iter().position(|(_, panel)| *panel == editor.panel);
    let parts = parts.map(|(label, panel)| (label, TweakCommand::ShowPanel(panel).into()));
    let close = icon_button(tokens, "close", words.close_tweaks())
        .on_click(TweakCommand::Close.into())
        .margin_right(-6.0);
    let title = row()
        .gap(8.0)
        .child(name(view, tweak))
        .child(
            switch(
                tokens,
                words.tweak_is_on(),
                tweak.enabled,
                TweakCommand::Toggle(tweak.id).into(),
            )
            .tooltip(words.tweak_is_on()),
        )
        .child(close);
    column()
        .padding_x(16.0)
        .padding_top(12.0)
        .padding_bottom(12.0)
        .child(title)
        .child(site(view, editor, tweak))
        .child(segmented(tokens, words.tweak_part(), parts, shown.unwrap_or(0)).margin_top(10.0))
}

/// The name, edited where it stands.
fn name(view: &View<'_>, tweak: &Tweak) -> Element {
    let colors = view.tokens().colors;
    let edited = tweak.clone();
    text_field(tweak.name.clone())
        .on_change(move |name| with(&edited, |tweak| tweak.name = name))
        .placeholder(view.words.tweak_name())
        .hint_color(colors.text_muted)
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .element()
        .label(view.words.tweak_name())
        .fill_space()
        .min_width(0.0)
        .height(30.0)
        .margin_left(-8.0)
        .padding_x(8.0)
        .padding_y(4.0)
        .radius(8.0)
        .font(15.0, 22.0)
        .weight(600)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .when_focused(|s| s.fill(colors.surface).border(2.0, colors.accent))
}

/// The site, and its other tweaks.
fn site(view: &View<'_>, editor: &TweakEditor, tweak: &Tweak) -> Element {
    let tokens = *view.tokens();
    let colors = tokens.colors;
    let tab = editor.tab;
    let siblings: Vec<_> = view
        .state
        .tweaks_of(tab)
        .into_iter()
        .map(|sibling| (sibling.name.clone(), sibling.id))
        .collect();
    let current = tweak.id;
    let new = view.words.new_tweak_for(&tweak.host);
    let paste = view.words.paste_tweak();
    let list = move || {
        let siblings = siblings.iter().map(|(name, id)| {
            let choose = TweakCommand::EditTweak(*id);
            MenuItem::new(name.clone(), choose.into()).checked(*id == current)
        });
        let add = MenuItem::new(new.clone(), Command::from(TweakCommand::Add(tab)));
        let paste = MenuItem::new(paste.clone(), Command::from(TweakCommand::Import));
        let others = [
            MenuItem::separator(),
            add.icon("plus"),
            paste.icon("clipboard"),
        ];
        menu(&tokens, siblings.chain(others))
    };
    row()
        .role(Role::Button)
        .label(view.words.tweaks_of(&tweak.host))
        .align_self(Align::Start)
        .max_width(percent(100.0))
        .height(22.0)
        .gap(2.0)
        .margin_left(-8.0)
        .padding_left(8.0)
        .padding_right(4.0)
        .radius(6.0)
        .color(colors.text_muted)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover))
        .when_open(|s| s.fill(colors.pressed))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(text(tweak.host.clone()).truncate().min_width(0.0))
        .child(icon("chevron-down").square(14.0).shrink(0.0).decorative())
        .popup(list)
}

pub(super) fn footer(view: &View<'_>, tweak: &Tweak) -> Element {
    let tokens = view.tokens();
    let words = view.words;
    let id = tweak.id;
    let neutral = Tweak {
        name: tweak.name.clone(),
        enabled: tweak.enabled,
        ..Tweak::new(id, tweak.host.clone())
    };
    let actions = row()
        .gap(4.0)
        .padding_x(8.0)
        .padding_y(8.0)
        .child(
            button(tokens, ButtonLook::Quiet, words.reset_tweak())
                .padding_x(8.0)
                .disabled(*tweak == neutral)
                .on_click(TweakCommand::Reset(id).into()),
        )
        .child(spacer())
        .child(
            icon_button(tokens, "copy", words.copy_tweak())
                .on_click(TweakCommand::Export(id).into()),
        )
        .child(delete_button(view, tweak));
    column().child(separator(tokens)).child(actions)
}

/// Deleting cannot be undone: the button asks before it does.
pub(crate) fn delete_button(view: &View<'_>, tweak: &Tweak) -> Element {
    let tokens = *view.tokens();
    let words = view.words;
    let id = tweak.id;
    let host = tweak.host.clone();
    let question = move || {
        let hint = text(words.delete_tweak_hint(&host)).color(tokens.colors.text_muted);
        popover(&tokens)
            .role(Role::Dialog)
            .label(words.delete_tweak_question())
            .width(248.0)
            .child(text(words.delete_tweak_question()).weight(600))
            .child(hint)
            .child(confirm(&tokens, words.delete_tweak(), id))
    };
    icon_button(&tokens, "trash", words.delete_tweak()).popup(question)
}

fn confirm(
    tokens: &Tokens,
    label: std::borrow::Cow<'static, str>,
    id: solstice_domain::ids::TweakId,
) -> Element {
    button(tokens, ButtonLook::Danger, label)
        .align_self(Align::End)
        .margin_top(4.0)
        .autofocus()
        .on_click(TweakCommand::Delete(id).into())
        .dismisses()
}
