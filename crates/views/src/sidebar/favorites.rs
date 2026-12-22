//! The favourites: pebbles shared by every space of a profile.

use super::drag::{DraggedItems, aimed, in_hand};
use super::face::{Face, Sound};
use super::kit::Kit;
use super::menus;
use super::parts::{rename_field, step};
use crate::Element;
use crate::view::View;
use solstice_application::features::sidebar::Renaming;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::{Point as Spot, Rect as Area};
use solstice_domain::ids::{ItemId, ProfileId, TabId};
use solstice_domain::layout::{
    FavoritesGrid, FavoritesZone, PEBBLE, ROW_HEIGHT, SidebarZones, sidebar_drop,
};
use solstice_domain::workspace::Section;
use solstice_ui::prelude::*;

/// Height of the place where a first favourite can be dropped, before anything comes near.
const EMPTY: f32 = 20.0;

pub(super) fn view(view: &View<'_>, kit: &Kit) -> Element {
    let bounds = view.layout.sidebar.unwrap_or(view.layout.floating_sidebar);
    let workspace = view.state.workspace_of(view.window);
    let profile = view.state.active_profile(view.window);
    let profile = profile.and_then(|profile| workspace.profile(profile));
    let Some(profile) = profile else {
        return column();
    };
    let tabs = &profile.favorites;
    let grid = FavoritesGrid::new(Spot::default(), bounds.width, tabs.len());
    let shown = view.state.active_panes(view.window);
    let pebbles = tabs.iter().zip(grid.pebbles()).filter_map(|(tab, place)| {
        let face = Face::of(view, &shown, *tab)?;
        Some(pebble(kit, &face).left(place.x).top(place.y))
    });
    let area = column()
        .key(("favorites", profile.id.0))
        .role(Role::List)
        .label(view.words.sidebar_favorites())
        .shrink(0.0)
        .full_width()
        .arrow_keys(ArrowKeys::GRID)
        .transition_of([Property::Height, Property::Opacity], motion::ROWS)
        .children(pebbles);
    let area = if tabs.is_empty() {
        invitation(area, view, kit)
    } else {
        area.height(grid.height())
    };
    let named = tabs
        .iter()
        .find(|tab| view.window.sidebar.renaming == Some(Renaming::Item((**tab).into())));
    let naming = named
        .and_then(|tab| Face::of(view, &shown, *tab))
        .map(|face| naming(kit, &face));
    column()
        .shrink(0.0)
        .full_width()
        .gap(6.0)
        .child(receive(area, profile.id, tabs, bounds.width, kit))
        .children(naming)
}

/// A pebble shows no name to type over: the name is typed under them all.
fn naming(kit: &Kit, face: &Face) -> Element {
    let item = face.item();
    let label = kit.words.sidebar_rename_field();
    let field = rename_field(&kit.tokens, label, &face.title, move |name| {
        TabCommand::Rename { item, name }.into()
    });
    row()
        .shrink(0.0)
        .height(ROW_HEIGHT)
        .padding_x(10.0)
        .gap(12.0)
        .child(face.picture(&kit.tokens, 18.0))
        .child(field)
}

/// Without any favourite there is nothing to see, but a place opens when a tab comes near.
fn invitation(area: Element, view: &View<'_>, kit: &Kit) -> Element {
    let colors = kit.tokens.colors;
    area.height(EMPTY)
        .margin_y(-8.0)
        .opacity(0.0)
        .centered()
        .clip()
        .radius(12.0)
        .when_drop_target(|s| s.height(PEBBLE + 16.0).fill(colors.surface).opacity(1.0))
        .child(
            text(view.words.sidebar_favorites_drop())
                .font(11.0, 14.0)
                .color(colors.text_muted)
                .truncate()
                .decorative(),
        )
}

fn receive(element: Element, profile: ProfileId, tabs: &[TabId], width: f32, kit: &Kit) -> Element {
    let items: Vec<ItemId> = tabs.iter().map(|tab| ItemId::from(*tab)).collect();
    let aim = move |carried: Carried<'_, DraggedItems>| {
        let bounds = carried.spot.bounds;
        let area = Area::new(bounds.x, bounds.y, bounds.width, bounds.height);
        let zones = SidebarZones {
            favorites: Some(FavoritesZone {
                profile,
                area,
                grid: FavoritesGrid::new(Spot::new(area.x, area.y), width, items.len()),
                items: &items,
            }),
            rows: &[],
        };
        let pointer = carried.spot.position;
        let dragged = carried.payload.0.first()?;
        sidebar_drop(&zones, *dragged, Spot::new(pointer.x, pointer.y))
    };
    aimed(element, aim, kit.tokens.colors.accent)
}

fn pebble(kit: &Kit, face: &Face) -> Element {
    let colors = kit.tokens.colors;
    let item = face.item();
    let menu = menus::of_tab(kit, face, Section::Favorites);
    let (rest, ring) = if face.shown {
        (colors.selected, colors.accent)
    } else {
        (colors.surface, colors.separator.alpha(0.7))
    };
    let tooltip = match &face.away_from {
        Some(home) => format!("{} \u{b7} {home}", face.title),
        None => face.title.clone(),
    };
    row()
        .key(("tab", face.tab.0))
        .absolute()
        .square(PEBBLE)
        .centered()
        .radius(PEBBLE / 2.0)
        .fill(rest)
        .border(if face.shown { 2.0 } else { 1.0 }, ring)
        .role(Role::ListItem)
        .label(face.title.clone())
        .tooltip(tooltip)
        .selected(face.shown)
        .when_some(face.condition(kit), Element::description)
        .transition(motion::TOUCH)
        .glide(motion::ROWS)
        .presence(Presence::fade().scale(0.6), motion::ROWS)
        .when_hovered(|s| if face.shown { s } else { s.fill(colors.hover) })
        .when_pressed(|s| s.scale(0.94))
        .when_dragged(|s| s.opacity(0.35))
        .when_focus_visible(|s| s.border(2.0, colors.text))
        .on_click(TabCommand::Activate(item).into())
        .on_middle_click(TabCommand::Close(item).into())
        .on_key(Key::Delete, TabCommand::Close(item).into())
        .on_key((Modifiers::ALT, Key::ArrowUp), step(item, false))
        .on_key((Modifiers::ALT, Key::ArrowDown), step(item, true))
        .draggable(DraggedItems(vec![item]))
        .lift(in_hand(&kit.tokens))
        .context_menu(move || menu.open())
        .child(face.picture(&kit.tokens, 20.0))
        .children(badge(kit, face))
}

/// A small disc at the foot of the pebble: what goes on in there.
fn badge(kit: &Kit, face: &Face) -> Option<Element> {
    let colors = kit.tokens.colors;
    let (name, color) = match (face.trouble, face.sound) {
        (Some(_), _) => ("warning", colors.danger),
        (None, Some(Sound::Muted)) => ("volume-off", colors.text_muted),
        (None, Some(Sound::Heard)) => ("volume", colors.text),
        (None, None) if face.away_from.is_some() => ("arrow-up-right", colors.text_muted),
        (None, None) => return None,
    };
    Some(
        row()
            .key("badge")
            .absolute()
            .right(-2.0)
            .bottom(-2.0)
            .square(18.0)
            .centered()
            .radius(9.0)
            .fill(colors.panel)
            .color(color)
            .presence(Presence::fade().scale(0.5), motion::TOUCH)
            .child(icon(name).square(12.0).decorative())
            .ignore_pointer(),
    )
}
