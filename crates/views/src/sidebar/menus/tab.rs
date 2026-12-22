//! Tabs, splits, and several rows at once.

use super::{Item, Menu, grouped, to_another_space};
use crate::sidebar::face::{Face, Sound};
use crate::sidebar::kit::Kit;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::{ItemId, SplitId, TabId};
use solstice_domain::shortcuts::ids;
use solstice_domain::workspace::{Section, SplitAxis, SplitSide};
use solstice_ui::controls::MenuItem;

pub(in crate::sidebar) fn of_tab(kit: &Kit, face: &Face, section: Section) -> Menu {
    if kit.selects_with_others(face.item()) {
        return of_selection(kit);
    }
    let face = face.clone();
    Menu::new(kit, move |kit| {
        let item = face.item();
        grouped([
            page(kit, &face),
            place(kit, &face, section),
            arrange(kit, item, Some(face.tab), section),
            closing(kit, item, section),
        ])
    })
}

pub(in crate::sidebar) fn of_split(
    kit: &Kit,
    split: SplitId,
    axis: SplitAxis,
    panes: &[Face],
    section: Section,
) -> Menu {
    let item = ItemId::from(split);
    if kit.selects_with_others(item) {
        return of_selection(kit);
    }
    let panes: std::rc::Rc<[(TabId, String)]> = panes
        .iter()
        .map(|face| (face.tab, face.title.clone()))
        .collect();
    Menu::new(kit, move |kit| {
        let words = kit.words;
        let shape = |label, wanted: SplitAxis| {
            MenuItem::new(label, SplitCommand::ToggleAxis(split).into())
                .checked(axis == wanted)
                .disabled(axis == wanted)
        };
        let shapes = vec![
            shape(words.row_split_side_by_side(), SplitAxis::Row),
            shape(words.row_split_stacked(), SplitAxis::Column),
        ];
        let panes = panes.clone();
        let take_out = MenuItem::submenu(words.row_take_out(), move || {
            let panes = panes.iter();
            panes
                .map(|(tab, title)| MenuItem::new(title.clone(), SplitCommand::Detach(*tab).into()))
                .collect()
        });
        let separate = kit.action(ids::SEPARATE_SPLIT, SplitCommand::Separate(split));
        let mut kept = vec![pin(kit, item, section)];
        kept.extend(to_another_space(kit, vec![item]));
        grouped([
            shapes,
            vec![take_out, separate],
            kept,
            arrange(kit, item, None, section),
            closing(kit, item, section),
        ])
    })
}

/// Several rows, whichever one was pressed.
fn of_selection(kit: &Kit) -> Menu {
    Menu::new(kit, |kit| {
        let words = kit.words;
        let items = kit.selection.to_vec();
        let folder = MenuItem::new(
            words.row_in_folder(),
            FolderCommand::Wrap(items.clone()).into(),
        )
        .icon("folder-plus");
        let mut moves = vec![folder];
        moves.extend(to_another_space(kit, items.clone()));
        grouped([
            vec![MenuItem::heading(words.row_selected(items.len()))],
            moves,
            vec![
                MenuItem::new(
                    words.row_clear_selection(),
                    SidebarCommand::ClearSelection.into(),
                ),
                MenuItem::new(
                    words.row_close_selected(),
                    TabCommand::CloseSelection.into(),
                )
                .icon("close"),
            ],
        ])
    })
}

/// What the page can do.
fn page(kit: &Kit, face: &Face) -> Vec<Item> {
    let tab = face.tab;
    let mut items = Vec::new();
    if face.loaded {
        let reload = PageCommand::Reload {
            ignore_cache: false,
        };
        items.push(
            kit.action(ids::RELOAD, Command::Page(tab, reload))
                .icon("reload"),
        );
        let (icon, label) = if face.sound == Some(Sound::Muted) {
            ("volume", kit.words.sidebar_unmute_tab())
        } else {
            ("volume-off", kit.words.sidebar_mute_tab())
        };
        let mute = Command::Page(tab, PageCommand::ToggleMute);
        items.push(kit.entry(ids::TOGGLE_MUTE, label, mute).icon(icon));
    }
    items.push(
        kit.action(ids::COPY_ADDRESS, TabCommand::CopyAddress(tab))
            .icon("copy"),
    );
    items.push(kit.action(ids::COPY_ADDRESS_AS_MARKDOWN, TabCommand::CopyMarkdown(tab)));
    items
}

/// Where the tab is kept.
fn place(kit: &Kit, face: &Face, section: Section) -> Vec<Item> {
    let (words, item, tab) = (kit.words, face.item(), face.tab);
    let favorite = section == Section::Favorites;
    let (icon, label) = if favorite {
        ("star-filled", words.row_remove_favorite())
    } else {
        ("star", words.row_add_favorite())
    };
    let mut items = Vec::new();
    if let Some(home) = &face.away_from {
        let back = words.sidebar_return_to(home);
        items.push(
            kit.entry(ids::RETURN_HOME, back, TabCommand::ReturnHome(tab))
                .icon("home"),
        );
        items.push(MenuItem::new(
            words.row_set_home(),
            TabCommand::SetHome(tab).into(),
        ));
    }
    if !favorite {
        items.push(pin(kit, item, section));
    }
    let star = TabCommand::ToggleFavorite(tab);
    items.push(kit.entry(ids::TOGGLE_FAVORITE, label, star).icon(icon));
    items.extend(to_another_space(kit, vec![item]));
    items
}

fn pin(kit: &Kit, item: ItemId, section: Section) -> Item {
    let (icon, label) = if section.is_kept() {
        ("unpin", kit.words.row_unpin())
    } else {
        ("pin", kit.words.row_pin())
    };
    kit.entry(ids::TOGGLE_PIN, label, TabCommand::TogglePin(item))
        .icon(icon)
}

/// How the row is laid out among the others.
fn arrange(kit: &Kit, item: ItemId, tab: Option<TabId>, section: Section) -> Vec<Item> {
    let words = kit.words;
    let mut items = Vec::new();
    // A pebble shows no name to type over.
    if section != Section::Favorites {
        let rename = SidebarCommand::StartRenaming(Renaming::Item(item));
        let rename = kit.entry(ids::RENAME_TAB, words.row_rename(), rename);
        items.push(rename.icon("edit"));
    }
    items.extend([
        kit.entry(
            ids::DUPLICATE_TAB,
            words.row_duplicate(),
            TabCommand::Duplicate(item),
        ),
        MenuItem::new(
            words.row_in_folder(),
            FolderCommand::Wrap(vec![item]).into(),
        )
        .icon("folder-plus"),
    ]);
    let target = kit.beside.filter(|target| *target != item);
    if let Some((target, tab)) = target.zip(tab) {
        let show = move |side| Command::from(SplitCommand::With { target, tab, side });
        let beside = MenuItem::submenu(words.row_beside(), move || {
            vec![
                MenuItem::new(words.row_beside_right(), show(SplitSide::Right)).icon("split-right"),
                MenuItem::new(words.row_beside_below(), show(SplitSide::Bottom)).icon("split-down"),
            ]
        });
        items.push(beside);
    }
    items
}

fn closing(kit: &Kit, item: ItemId, section: Section) -> Vec<Item> {
    let words = kit.words;
    let close = kit
        .entry(
            ids::CLOSE_TAB,
            words.sidebar_close(),
            TabCommand::Close(item),
        )
        .icon("close");
    if section.is_kept() {
        let remove = MenuItem::new(words.row_remove(), TabCommand::Remove(item).into())
            .icon("trash")
            .danger();
        return vec![close, remove];
    }
    let mut items = Vec::new();
    if let ItemId::Tab(tab) = item {
        items.push(
            MenuItem::new(words.sidebar_put_to_sleep(), TabCommand::Unload(tab).into())
                .icon("moon"),
        );
    }
    items.extend([
        close,
        MenuItem::new(
            words.row_close_others(),
            TabCommand::CloseOthers(item).into(),
        ),
        MenuItem::new(words.row_close_below(), TabCommand::CloseBelow(item).into()),
    ]);
    items
}
