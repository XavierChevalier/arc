//! The name of a space, above its rows.

use super::drag::receive;
use super::glyphs::glyph;
use super::kit::Kit;
use super::menus;
use super::parts::{label, rename_field, small_button};
use crate::Element;
use crate::view::View;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::state::WindowKind;
use solstice_domain::geometry::{Point as Spot, Rect as Area};
use solstice_domain::layout::{RowKind, SidebarRow};
use solstice_domain::workspace::{Container, Space};
use solstice_ui::prelude::*;
use std::rc::Rc;

const HEIGHT: f32 = 28.0;

pub(super) fn view(view: &View<'_>, kit: &Kit, space: &Space, width: f32) -> Element {
    let row = row()
        .key("heading")
        .height(HEIGHT)
        .shrink(0.0)
        .padding_left(9.0)
        .padding_right(2.0)
        .gap(8.0)
        .radius(9.0)
        .hover_group();
    if view.window.kind == WindowKind::Private {
        return row.child(private_chip(kit));
    }
    let renaming = Renaming::Space(space.id);
    let being_named = view.window.sidebar.renaming == Some(renaming);
    let row = row.child(glyph(&space.icon, 16.0)).child(if being_named {
        name_field(kit, space)
    } else {
        name(view, kit, space)
    });
    let row = row.when(!being_named, |row| {
        row.on_double_click(SidebarCommand::StartRenaming(renaming).into())
    });
    let menu = Rc::new(menus::of_space(kit, space.id));
    let options = {
        let menu = menu.clone();
        small_button(&kit.tokens, "dots", kit.words.space_menu(&space.name))
            .key("options")
            .opacity(0.0)
            .when_group_hovered(|s| s.opacity(1.0))
            .when_focus_visible(|s| s.opacity(1.0))
            .when_open(|s| s.opacity(1.0))
            .popup(move || menu.open())
    };
    let row = row.context_menu(move || menu.open()).child(options);
    // What is dropped on the name becomes the first pinned row.
    let place = SidebarRow {
        rect: Area::new(0.0, 0.0, width, HEIGHT),
        kind: RowKind::Label(Container::Pinned(space.id)),
    };
    let rows = Rc::from([place]);
    receive(row, &rows, Spot::default(), kit.tokens.colors.accent)
}

fn name(view: &View<'_>, kit: &Kit, space: &Space) -> Element {
    let workspace = view.state.workspace_of(view.window);
    // Whose cookies are used matters as soon as there is a choice.
    let several = workspace.profiles().len() > 1;
    let profile = workspace.profile(space.profile).filter(|_| several);
    row()
        .fill_space()
        .gap(6.0)
        .child(
            text(space.name.clone())
                .font(13.0, 18.0)
                .weight(600)
                .truncate()
                .heading(2),
        )
        .children(profile.map(|profile| {
            label(&kit.tokens, profile.name.clone())
                .key("profile")
                .weight(500)
                .truncate()
                .grow(1.0)
                .basis(0.0)
                .min_width(0.0)
        }))
}

fn name_field(kit: &Kit, space: &Space) -> Element {
    let id = space.id;
    let label = kit.words.sidebar_rename_field();
    rename_field(&kit.tokens, label, &space.name, move |name| {
        SpaceCommand::Rename { space: id, name }.into()
    })
}

/// Says that nothing is kept, all the time.
fn private_chip(kit: &Kit) -> Element {
    let colors = kit.tokens.colors;
    row()
        .key("private")
        .height(24.0)
        .margin_left(-4.0)
        .padding_left(8.0)
        .padding_right(10.0)
        .gap(6.0)
        .radius(12.0)
        .fill(colors.accent.alpha(0.2))
        .border(1.0, colors.accent.alpha(0.45))
        .role(Role::Status)
        .label(kit.words.sidebar_private_window())
        .description(kit.words.sidebar_private_window_note())
        .tooltip(kit.words.sidebar_private_window_note())
        .child(icon("window-private").square(15.0).decorative())
        .child(
            text(kit.words.sidebar_private_window())
                .font(12.0, 16.0)
                .weight(600)
                .single_line(),
        )
}
