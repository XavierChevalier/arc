//! Tweaks received from someone: the user sees what they are before they get in.

use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::tweaks::TweakCommand;
use solstice_domain::tweaks::ImportedTweak;
use solstice_ui::controls::{ButtonLook, button, dialog};
use solstice_ui::prelude::*;

/// Asked in the window that read the clipboard.
pub(crate) fn import_question(view: &View<'_>) -> Option<Element> {
    let import = view.state.tweak_import.as_ref()?;
    if import.window != view.window.id {
        return None;
    }
    let tokens = view.tokens();
    let words = view.words;
    let title = match import.tweaks.len() {
        1 => words.add_tweak_title(),
        count => words.add_tweaks_title(count),
    };
    let scripted = import
        .tweaks
        .iter()
        .any(|received| received.withheld_script.is_some());
    let accept = |with_scripts| Command::from(TweakCommand::AcceptImport { with_scripts });
    let cancel = Command::from(TweakCommand::CancelImport);
    let question = dialog(tokens, title, cancel.clone())
        .width(460.0)
        .body(
            column()
                .gap(12.0)
                .children(import.tweaks.iter().map(|received| card(view, received))),
        )
        .action(button(tokens, ButtonLook::Quiet, words.dont_add()).on_click(cancel));
    let question = if scripted {
        question
            .action(
                button(tokens, ButtonLook::Plain, words.add_with_scripts()).on_click(accept(true)),
            )
            .action(
                button(tokens, ButtonLook::Primary, words.add_without_scripts())
                    .autofocus()
                    .on_click(accept(false)),
            )
    } else {
        question.action(
            button(tokens, ButtonLook::Primary, words.add_tweaks())
                .autofocus()
                .on_click(accept(false)),
        )
    };
    Some(question.element().key("tweak-import"))
}

fn card(view: &View<'_>, received: &ImportedTweak) -> Element {
    let colors = view.tokens().colors;
    let words = view.words;
    let tweak = &received.tweak;
    let script = received.withheld_script.as_ref().map(|script| {
        column()
            .gap(6.0)
            .child(warning(view, words.tweak_has_script()).weight(600))
            .child(text(words.tweak_script_warning(&tweak.host)).color(colors.text_muted))
            .child(source(view, script))
    });
    let remote = received
        .loads_remote_files
        .then(|| warning(view, words.tweak_remote_warning()));
    column()
        .key(("received", tweak.id.0))
        .gap(10.0)
        .padding(12.0)
        .radius(10.0)
        .fill(colors.surface)
        .child(
            column()
                .child(text(tweak.name.clone()).weight(600).truncate())
                .child(
                    text(tweak.host.clone())
                        .color(colors.text_muted)
                        .truncate_middle(),
                ),
        )
        .children(remote)
        .children(script)
}

fn warning(view: &View<'_>, words: std::borrow::Cow<'static, str>) -> Element {
    row()
        .gap(8.0)
        .align(Align::Start)
        .child(
            icon("warning")
                .square(18.0)
                .shrink(0.0)
                .color(view.tokens().colors.warning)
                .decorative(),
        )
        .child(text(words).fill_space().min_width(0.0))
}

/// The whole script, as it would run.
fn source(view: &View<'_>, script: &str) -> Element {
    let colors = view.tokens().colors;
    column()
        .label(view.words.script())
        .role(Role::Code)
        .focusable()
        .max_height(160.0)
        .scroll_y()
        .padding(10.0)
        .radius(8.0)
        .fill(colors.panel)
        .border(1.0, colors.separator)
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(text(script.to_owned()).mono().font(12.0, 18.0))
}
