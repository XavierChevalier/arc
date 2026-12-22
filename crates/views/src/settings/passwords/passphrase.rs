//! Where a passphrase is typed: to open the vault, or to protect it from now on.
//!
//! The text belongs to the toolkit until it is sent. Neither the state nor the messages of each
//! key hold it.

use crate::Element;
use crate::library::parts::detail;
use crate::settings::parts::form;
use crate::view::View;
use solstice_application::features::passwords::{PassphraseProblem, PasswordCommand};
use solstice_application::ports::engine::Secret;
use solstice_ui::controls::{ButtonLook, button, icon_button, text_input, with_problem};
use solstice_ui::prelude::*;

const PASSPHRASE: &str = "passphrase";

/// Opens a locked vault.
pub(super) fn unlock(view: &View<'_>) -> Element {
    let tokens = &view.look.on_panel();
    let send = button(tokens, ButtonLook::Primary, view.words.vault_unlock()).sends();
    row()
        .role(Role::Form)
        .label(view.words.vault_locked())
        .align(Align::Start)
        .gap(8.0)
        .full_width()
        .max_width(340.0)
        .child(field(view).fill_space())
        .child(send.margin_top(1.0))
        .on_send(|entries| PasswordCommand::Unlock(Secret::new(entries.text(PASSPHRASE))).into())
}

/// Protects the vault with a passphrase of the user.
pub(super) fn choose(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let cancel = button(tokens, ButtonLook::Quiet, words.vault_cancel())
        .on_click(PasswordCommand::CancelPassphrase.into());
    let send = button(tokens, ButtonLook::Primary, words.vault_choose_action()).sends();
    let name = detail(tokens, words.vault_choose())
        .weight(500)
        .decorative();
    let field = column().gap(5.0).child(name).child(field(view));
    form(
        [field, detail(tokens, words.vault_choose_note())],
        [cancel, send],
    )
    .key("passphrase")
    .label(words.vault_choose())
    .on_escape(PasswordCommand::CancelPassphrase.into())
    .on_send(|entries| PasswordCommand::SetPassphrase(Secret::new(entries.text(PASSPHRASE))).into())
}

fn field(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let form = view.state.vault.passphrase;
    let input = text_field("").kept(PASSPHRASE).password(!form.is_readable);
    let input = text_input(tokens, words.vault_passphrase(), input)
        .padding_right(38.0)
        .autofocus();
    let (picto, name) = if form.is_readable {
        ("eye-off", words.vault_mask_passphrase())
    } else {
        ("eye", words.vault_read_passphrase())
    };
    let look = icon_button(tokens, picto, name)
        .key("look")
        .absolute()
        .right(3.0)
        .top(3.0)
        .size(26.0, 26.0)
        .radius(6.0)
        .on_click(PasswordCommand::ShowPassphrase(!form.is_readable).into());
    let problem = form.problem.map(|problem| match problem {
        PassphraseProblem::Wrong => words.vault_wrong(),
        PassphraseProblem::TooShort => words.vault_too_short(),
    });
    with_problem(tokens, input, problem).child(look)
}
