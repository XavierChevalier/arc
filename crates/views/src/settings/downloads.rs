//! Where files go.

use super::parts::{Group, Words, change, page, setting, switch_row};
use crate::Element;
use crate::view::View;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::{LibrarySection, SettingsSection};
use solstice_ui::controls::{ButtonLook, button, icon_button, with_icon};
use solstice_ui::prelude::*;
use std::path::Path;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let ask = view.state.settings.ask_where_to_save;
    let group = Group::new(words.settings_files())
        .row(folder(view))
        .row(switch_row(
            view,
            words.settings_ask_where(),
            words.settings_ask_where_hint(),
            ask,
            change(view, |s| s.ask_where_to_save = !s.ask_where_to_save),
        ));
    let tokens = view.tokens();
    let list = button(tokens, ButtonLook::Quiet, words.settings_see_downloads())
        .on_click(LibraryCommand::Open(LibrarySection::Downloads).into());
    let tools = vec![with_icon(tokens, list, "download")];
    page(
        view,
        SettingsSection::Downloads,
        tools,
        [group.element(view)],
    )
}

fn folder(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let chosen = view.state.settings.download_directory.as_deref();
    let folder = chosen.unwrap_or(&view.state.environment.downloads);
    let usual = chosen.is_some().then(|| {
        icon_button(tokens, "undo", words.settings_usual_folder())
            .key("usual")
            .on_click(change(view, |s| s.download_directory = None))
            .presence(Presence::fade().scale(0.8), motion::ROWS)
    });
    let choose = button(tokens, ButtonLook::Plain, words.settings_change_folder())
        .on_click(SettingsCommand::ChooseDownloadDirectory.into());
    let controls = row().gap(6.0).children(usual).child(choose);
    let place = short(view, folder);
    setting(
        view,
        words.settings_download_folder(),
        Some(place),
        controls,
    )
}

/// `~` stands for the folder of the user, as people read it.
fn short(view: &View<'_>, folder: &Path) -> Words {
    let home = view.state.environment.home.as_deref();
    let inside = home.and_then(|home| folder.strip_prefix(home).ok());
    match inside {
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
    .into()
}
