//! The menu of a page, where the pointer asked for it. It only offers what makes sense there.

use crate::Element;
use crate::accounts::Accounts;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::{PageCommand, PageMenu};
use solstice_application::features::find::FindCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{ContextTarget, EditCommand};
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use solstice_domain::shortcuts::ids;
use solstice_ui::controls::{MenuItem, menu};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Item = MenuItem<Command>;

/// The same layer as the menus of the toolkit.
const LAYER: i16 = 1000;
const SUGGESTIONS: usize = 5;
/// Letters of the selection quoted in the item that searches for it.
const QUOTED: usize = 28;

pub(super) fn view(view: &View<'_>, page_menu: &PageMenu) -> Option<Element> {
    let page = area_of(view, page_menu.tab)?;
    let spot = page_menu.target.position;
    let spot = Rect::new(page.x + spot.x, page.y + spot.y, 0.0, 0.0);
    let close = Command::Page(page_menu.tab, PageCommand::CloseMenu);
    let menu = menu(
        view.tokens(),
        Builder::new(view, page_menu.tab).items(&page_menu.target),
    )
    .key("page-menu")
    .label(view.words.page_menu())
    .layer(LAYER)
    .anchored_to(spot, Side::Below, Align::Start, 2.0)
    .focusable()
    .autofocus()
    .focus_trap()
    .on_escape(close.clone())
    .on_press_outside(close);
    Some(menu)
}

/// Where the page is, on the card or in a preview.
fn area_of(view: &View<'_>, tab: TabId) -> Option<Area> {
    let previewed = view
        .window
        .preview
        .is_some_and(|preview| preview.tab == tab);
    if previewed {
        return Some(view.state.preview_rect(view.window));
    }
    let tabs = view.state.active_panes(view.window);
    let index = tabs.iter().position(|pane| *pane == tab)?;
    let mut panes = view.layout.panes.iter();
    Some(panes.find(|pane| pane.index == index)?.rect)
}

/// Groups of items, with a line between those that have something to say.
struct Builder<'a> {
    view: &'a View<'a>,
    tab: TabId,
    items: Vec<Item>,
}

impl<'a> Builder<'a> {
    const fn new(view: &'a View<'a>, tab: TabId) -> Self {
        let items = Vec::new();
        Self { view, tab, items }
    }

    fn items(mut self, target: &ContextTarget) -> Vec<Item> {
        let selection = target.selection.as_deref().filter(|s| !s.trim().is_empty());
        let nothing = target.link.is_none() && target.image.is_none() && !target.editable;
        if target.editable && target.misspelled.is_some() {
            self.group(Self::spelling(&self, &target.spelling_suggestions));
        }
        if let Some(link) = &target.link {
            self.group(self.link(link));
        }
        if let Some(image) = &target.image {
            self.group(self.image(image));
        }
        if target.editable {
            let accounts = Accounts::of(self.view, self.tab);
            self.group(accounts.map(|known| known.items()).unwrap_or_default());
            self.group(self.history());
            self.group(self.clipboard(selection.is_some()));
        }
        if let Some(selection) = selection {
            self.group(self.selection(selection, target.editable));
        } else if nothing {
            self.group(self.navigation());
            self.group(self.page());
        }
        // The keys of the developer tools are not told here: they also close them.
        let inspect = PageCommand::Inspect(target.position);
        let inspect = self.item(self.view.words.page_menu_inspect(), inspect);
        self.group(vec![inspect.icon("cursor")]);
        self.items
    }

    fn group(&mut self, items: Vec<Item>) {
        if !self.items.is_empty() && !items.is_empty() {
            self.items.push(Item::separator());
        }
        self.items.extend(items);
    }

    fn item(&self, label: Cow<'static, str>, command: PageCommand) -> Item {
        Item::new(label, Command::Page(self.tab, command))
    }

    fn with_keys(&self, item: Item, action: &str) -> Item {
        let state = self.view.state;
        match state.keymap.shortcuts_of(action).first() {
            Some(keys) => item.keys(keys.label(state.environment.platform)),
            None => item,
        }
    }

    fn spelling(&self, suggestions: &[String]) -> Vec<Item> {
        if suggestions.is_empty() {
            let none = self.view.words.page_menu_no_suggestion();
            let dismiss = PageCommand::CloseMenu;
            return vec![self.item(none, dismiss).disabled(true)];
        }
        let replace = |word: &String| {
            let command = PageCommand::ReplaceMisspelled(word.clone());
            self.item(word.clone().into(), command).icon("sparkle")
        };
        suggestions.iter().take(SUGGESTIONS).map(replace).collect()
    }

    fn link(&self, link: &str) -> Vec<Item> {
        let words = self.view.words;
        let open = |label, icon, disposition| {
            let url = link.to_owned();
            self.item(label, PageCommand::OpenLink { url, disposition })
                .icon(icon)
        };
        let mut items = Vec::new();
        // An address to write to or a script is not a page that could be opened somewhere.
        if is_page(link) {
            items.push(open(
                words.page_menu_link_tab(),
                "plus",
                Disposition::NewTab,
            ));
            items.push(open(
                words.page_menu_link_behind(),
                "arrow-up-right",
                Disposition::BackgroundTab,
            ));
            items.push(open(
                words.page_menu_link_preview(),
                "eye",
                Disposition::Preview,
            ));
            if self.view.window.kind != WindowKind::Mini {
                items.push(open(
                    words.page_menu_link_split(),
                    "split-right",
                    Disposition::Split,
                ));
            }
            items.push(open(
                words.page_menu_link_mini(),
                "mini-window",
                Disposition::MiniWindow,
            ));
            let save = PageCommand::Download(link.into());
            items.push(
                self.item(words.page_menu_link_save(), save)
                    .icon("download"),
            );
        }
        let copy = PageCommand::CopyText(link.into());
        items.push(self.item(words.page_menu_link_copy(), copy).icon("link"));
        items
    }

    fn image(&self, image: &str) -> Vec<Item> {
        let words = self.view.words;
        let save = PageCommand::Download(image.into());
        let mut items = vec![self.item(words.page_menu_image_save(), save).icon("image")];
        // Pictures written in the page itself have an address nobody wants to see.
        if is_page(image) {
            let open = PageCommand::OpenLink {
                url: image.into(),
                disposition: Disposition::NewTab,
            };
            let copy = PageCommand::CopyText(image.into());
            items.insert(
                0,
                self.item(words.page_menu_image_tab(), open)
                    .icon("external"),
            );
            items.push(self.item(words.page_menu_image_copy(), copy).icon("copy"));
        }
        items
    }

    fn selection(&self, selection: &str, editable: bool) -> Vec<Item> {
        let words = self.view.words;
        let copy = PageCommand::Edit(EditCommand::Copy);
        let copy = self.item(words.page_menu_copy(), copy).icon("copy");
        let search = PageCommand::SearchSelection(selection.into());
        let search = self.item(words.page_menu_search(&quoted(selection)), search);
        let copy = (!editable).then_some(copy);
        copy.into_iter().chain([search.icon("search")]).collect()
    }

    fn history(&self) -> Vec<Item> {
        let words = self.view.words;
        let edit = |command| PageCommand::Edit(command);
        vec![
            self.item(words.page_menu_undo(), edit(EditCommand::Undo))
                .icon("undo"),
            self.item(words.page_menu_redo(), edit(EditCommand::Redo))
                .icon("redo"),
        ]
    }

    fn clipboard(&self, selected: bool) -> Vec<Item> {
        let words = self.view.words;
        let edit = |label, command| self.item(label, PageCommand::Edit(command));
        let paste = edit(words.page_menu_paste(), EditCommand::Paste);
        vec![
            edit(words.page_menu_cut(), EditCommand::Cut).disabled(!selected),
            edit(words.page_menu_copy(), EditCommand::Copy)
                .icon("copy")
                .disabled(!selected),
            paste.icon("clipboard"),
            edit(words.page_menu_paste_plain(), EditCommand::PasteAsPlainText),
            edit(words.page_menu_select_all(), EditCommand::SelectAll),
        ]
    }

    fn navigation(&self) -> Vec<Item> {
        let words = self.view.words;
        let page = self.view.state.page(self.tab).map(|page| &page.page);
        let back = page.is_some_and(|page| page.can_go_back);
        let forward = page.is_some_and(|page| page.can_go_forward);
        let reload = PageCommand::Reload {
            ignore_cache: false,
        };
        let items = [
            (
                words.page_back(),
                "back",
                ids::BACK,
                PageCommand::Back,
                back,
            ),
            (
                words.page_forward(),
                "forward",
                ids::FORWARD,
                PageCommand::Forward,
                forward,
            ),
            (words.page_reload(), "reload", ids::RELOAD, reload, true),
        ];
        let items = items.map(|(label, icon, action, command, enabled)| {
            let item = self.item(label, command).icon(icon);
            self.with_keys(item, action).disabled(!enabled)
        });
        items.into()
    }

    fn page(&self) -> Vec<Item> {
        let words = self.view.words;
        let find = Item::new(words.page_menu_find(), FindCommand::Open.into());
        let address = TabCommand::CopyAddress(self.tab).into();
        let address = Item::new(words.page_menu_copy_address(), address);
        let print = self.item(words.page_menu_print(), PageCommand::Print);
        let source = self.item(words.page_menu_source(), PageCommand::ViewSource);
        vec![
            self.with_keys(find.icon("search"), ids::FIND),
            self.with_keys(address.icon("link"), ids::COPY_ADDRESS),
            self.with_keys(print.icon("printer"), ids::PRINT),
            self.item(words.page_menu_pdf(), PageCommand::SavePdf)
                .icon("file"),
            self.with_keys(source.icon("code"), ids::VIEW_SOURCE),
        ]
    }
}

fn is_page(address: &str) -> bool {
    ["https://", "http://", "file://"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
}

/// The start of a selection on one line, to show what will be searched for.
fn quoted(selection: &str) -> String {
    let mut words = selection.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((end, _)) = words.char_indices().nth(QUOTED) {
        words.truncate(end);
        words.push('…');
    }
    words
}
