//! "Are you sure?"

use crate::Element;
use crate::library::parts::origin_name;
use crate::prompts::page_text;
use crate::stage::lettering;
use crate::view::View;
use crate::words::Words;
use solstice_application::Command;
use solstice_application::state::{Confirmation, Question};
use solstice_ui::controls::{ButtonLook, button, dialog};
use std::borrow::Cow;

type Written = Cow<'static, str>;

struct Asked {
    title: Written,
    /// What would be lost.
    hint: Written,
    action: Written,
}

/// Enter keeps everything as it is: what is asked here cannot be undone.
pub(crate) fn view(view: &View<'_>, confirmation: &Confirmation) -> Element {
    let tokens = &view.look.on_panel();
    let asked = asked(view.words, &confirmation.question);
    let cancel = button(tokens, ButtonLook::Plain, view.words.confirm_cancel())
        .on_click(Command::Confirm(false))
        .autofocus();
    let agree = button(tokens, ButtonLook::Danger, asked.action);
    let dialog = dialog(tokens, asked.title, Command::Confirm(false))
        .width(380.0)
        .body(lettering::muted(tokens, asked.hint))
        .action(cancel)
        .action(agree.on_click(Command::Confirm(true)));
    dialog.element().key("confirm")
}

fn asked(words: Words, question: &Question) -> Asked {
    let (title, hint, action) = match question {
        Question::DeleteSpace { name, tabs } => (
            words.confirm_delete_space(name),
            match tabs {
                0 => words.confirm_delete_space_empty(),
                1 => words.confirm_delete_space_one(),
                many => words.confirm_delete_space_tabs(*many),
            },
            words.confirm_delete_space_action(),
        ),
        Question::DeleteFolder { name, tabs } => (
            words.confirm_delete_folder(name),
            match tabs {
                0 => words.confirm_delete_folder_empty(),
                1 => words.confirm_delete_folder_one(),
                many => words.confirm_delete_folder_tabs(*many),
            },
            words.confirm_delete_folder_action(),
        ),
        Question::DeleteProfile { name } => (
            words.confirm_delete_profile(name),
            words.confirm_delete_profile_hint(),
            words.confirm_delete_profile_action(),
        ),
        Question::DeleteBoard { name } => (
            words.confirm_delete_board(name),
            words.confirm_delete_board_hint(),
            words.confirm_delete_board_action(),
        ),
        Question::ClearArchive => (
            words.confirm_clear_archive(),
            words.confirm_clear_archive_hint(),
            words.confirm_clear_archive_action(),
        ),
        Question::ClearData => (
            words.confirm_clear_data(),
            words.confirm_clear_data_hint(),
            words.confirm_clear_data_action(),
        ),
        Question::OpenDangerousFile { file_name } => (
            words.confirm_open_file(&page_text::plain_line(file_name, 200)),
            words.confirm_open_file_hint(),
            words.confirm_open_file_action(),
        ),
        Question::DeletePassword { origin } => (
            words.vault_confirm_delete(&page_text::plain_line(&origin_name(origin), 80)),
            words.vault_confirm_delete_note(),
            words.vault_confirm_delete_action(),
        ),
        Question::ResetPasswords => (
            words.confirm_reset_passwords(),
            words.confirm_reset_passwords_hint(),
            words.confirm_reset_passwords_action(),
        ),
        Question::SetPasswordsAside => (
            words.confirm_set_passwords_aside(),
            words.confirm_set_passwords_aside_hint(),
            words.confirm_set_passwords_aside_action(),
        ),
        Question::QuitDuringDownloads { count } => (
            words.confirm_quit(),
            match count {
                0 | 1 => words.confirm_quit_one(),
                many => words.confirm_quit_downloads(*many),
            },
            words.confirm_quit_action(),
        ),
    };
    Asked {
        title,
        hint,
        action,
    }
}
