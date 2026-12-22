//! Folders, ordinary and live.

use super::{Menu, grouped, to_another_space};
use crate::sidebar::glyphs::{GLYPHS, glyph};
use crate::sidebar::kit::Kit;
use crate::Element;
use solstice_application::Command;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_domain::ids::{FolderId, ItemId};
use solstice_domain::shortcuts::ids;
use solstice_domain::workspace::FolderContent;
use solstice_ui::controls::{MenuItem, menu};
use solstice_ui::prelude::*;

/// Icons on a line of the choice.
const COLUMNS: usize = 8;

pub(in crate::sidebar) fn of_folder(
    kit: &Kit,
    folder: FolderId,
    chosen: Option<String>,
    live: bool,
) -> Menu {
    Menu::of(kit, move |kit| {
        let words = kit.words;
        let item = ItemId::from(folder);
        let rename = SidebarCommand::StartRenaming(Renaming::Item(item));
        let mut first = vec![
            kit.entry(ids::RENAME_TAB, words.row_rename(), rename)
                .icon("edit"),
        ];
        first.extend(to_another_space(kit, vec![item]));
        let delete = |label, content| {
            MenuItem::new(label, FolderCommand::Delete { folder, content }.into())
        };
        let items = grouped([
            first,
            feed(kit, folder, live),
            vec![
                delete(words.folder_unwrap(), FolderContent::Keep),
                delete(words.folder_delete(), FolderContent::Archive)
                    .icon("trash")
                    .danger(),
            ],
            vec![MenuItem::heading(words.folder_icon())],
        ]);
        menu(&kit.tokens, items).child(icons(kit, folder, chosen.as_deref()))
    })
}

fn feed(kit: &Kit, folder: FolderId, live: bool) -> Vec<MenuItem<Command>> {
    let words = kit.words;
    let edit = FolderCommand::EditFeed(Some(folder)).into();
    if !live {
        return vec![MenuItem::new(words.folder_follow_feed(), edit).icon("rss")];
    }
    let refresh = FolderCommand::RefreshFeed(folder).into();
    let stop = FolderCommand::StopFeed(folder).into();
    vec![
        MenuItem::new(words.folder_refresh_feed(), refresh).icon("reload"),
        MenuItem::new(words.folder_edit_feed(), edit).icon("rss"),
        MenuItem::new(words.folder_stop_feed(), stop),
    ]
}

/// Every glyph at hand, instead of one more menu.
fn icons(kit: &Kit, folder: FolderId, chosen: Option<&str>) -> Element {
    let choice = |name: Option<&'static str>| {
        let label = match name {
            Some(name) => kit.words.glyph(name).unwrap_or(name).into(),
            None => kit.words.folder_plain_icon(),
        };
        let command = FolderCommand::SetIcon {
            folder,
            icon: name.map(str::to_owned),
        };
        let drawing = match name {
            Some(name) => glyph(name, 16.0),
            None => icon("folder").square(16.0),
        };
        let colors = kit.tokens.colors;
        row()
            .square(26.0)
            .centered()
            .radius(8.0)
            .role(Role::MenuItemRadio)
            .label(label.clone())
            .tooltip(label)
            .checked(chosen == name)
            .when(chosen == name, |choice| choice.fill(colors.selected))
            .focus_on_hover()
            .when_focused(|s| s.fill(colors.pressed))
            .on_click(command.into())
            .dismisses()
            .child(drawing)
    };
    let choices = std::iter::once(None).chain(GLYPHS.into_iter().map(Some));
    let choices: Vec<_> = choices.map(choice).collect();
    row()
        .key("icons")
        .wrap()
        .width(26.0 * COLUMNS as f32)
        .margin_x(3.0)
        .shrink(0.0)
        .children(choices)
}
