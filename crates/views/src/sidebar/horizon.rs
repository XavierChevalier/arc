//! The thin line at the foot of the sidebar on which the icons of the spaces rest. The space on
//! screen rises above it like a sun.

use super::drag::{DraggedItems, line, outline};
use super::glyphs::glyph;
use super::kit::Kit;
use super::menus;
use super::strip::Strip;
use crate::Element;
use crate::look::opaque;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::SpaceId;
use solstice_domain::shortcuts::{action, ids};
use solstice_domain::theme::brand::DAWN;
use solstice_domain::workspace::Space;
use solstice_ui::controls::{MenuItem, icon_button, menu};
use solstice_ui::prelude::*;
use std::ops::Range;

const HEIGHT: f32 = 44.0;
/// How far the line is from the bottom.
const LINE: f32 = 5.0;
/// Diameter of the sun.
const SUN: f32 = 26.0;
/// How far the sun climbs.
const RISE: f32 = 5.0;
/// A glyph is smaller than the sun: this puts its foot on the line.
const REST: f32 = 4.0;
const SLOTS: Range<f32> = 24.0..36.0;
const BUTTON: f32 = 26.0;
/// How long something must be held over a space before the window goes there.
const SPRING: f64 = 700.0;

/// A space being moved along the horizon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DraggedSpace(SpaceId);

pub(super) fn view(view: &View<'_>, kit: &Kit, strip: Strip, width: f32) -> Element {
    let private = view.window.kind == WindowKind::Private;
    let spaces = view.state.workspace_of(view.window).spaces();
    let room = width - 2.0 * (BUTTON + 6.0);
    let seen = in_sight(spaces.len(), strip.position, room);
    let hidden = seen.len() < spaces.len();
    let slot = room / (seen.len() + usize::from(hidden)).max(1) as f32;
    let slot = slot.clamp(SLOTS.start, SLOTS.end);
    let suns = seen
        .clone()
        .filter_map(|index| Some(sun(view, kit, strip, index, spaces.get(index)?, slot)));
    let color = line_color(kit);
    let suns = row()
        .key("spaces")
        .role(Role::TabList)
        .label(view.words.sidebar_spaces())
        .arrow_keys(ArrowKeys::HORIZONTAL)
        .children(suns);
    row()
        .key("horizon")
        .height(HEIGHT)
        .shrink(0.0)
        .gap(6.0)
        .align(Align::End)
        .child(library(kit))
        .child(ground(color))
        .child(suns)
        .children(hidden.then(|| every_space(kit)))
        .child(ground(color))
        .child(if private {
            row().width(BUTTON).shrink(0.0)
        } else {
            new_space(kit)
        })
}

fn line_color(kit: &Kit) -> Color {
    kit.tokens.colors.text_muted.alpha(0.45)
}

/// The spaces around the one on screen, when there are too many for the line.
fn in_sight(count: usize, position: f32, room: f32) -> Range<usize> {
    let slots = ((room / SLOTS.start).floor() as usize).max(2);
    if count <= slots {
        return 0..count;
    }
    // One place is taken by the button that shows them all.
    let slots = slots - 1;
    let middle = position.max(0.0).round() as usize;
    let start = middle.saturating_sub(slots / 2).min(count - slots);
    start..start + slots
}

/// The line on both sides of the spaces.
fn ground(color: Color) -> Element {
    row()
        .grow(1.0)
        .basis(0.0)
        .height(1.0)
        .margin_bottom(LINE)
        .margin_x(-6.0)
        .fill(color)
        .ignore_pointer()
}

fn sun(
    view: &View<'_>,
    kit: &Kit,
    strip: Strip,
    index: usize,
    space: &Space,
    slot: f32,
) -> Element {
    let colors = kit.tokens.colors;
    let (id, near) = (space.id, strip.nearness(index));
    let current = id == view.window.space;
    let disc = row()
        .key("disc")
        .absolute()
        .left((slot - SUN) / 2.0)
        .bottom(LINE + 1.0)
        .square(SUN)
        .centered()
        .radius(SUN / 2.0)
        .offset(0.0, REST - near * (RISE + REST))
        .fill(colors.selected.alpha(near))
        .shadow(halo(near))
        .opacity(0.55 + 0.45 * near)
        .when(near < 0.5, |disc| {
            disc.when_group_hovered(|s| s.opacity(0.95).offset(0.0, REST - 2.0))
        })
        .child(glyph(&space.icon, 16.0));
    let disc = disc.when(!strip.held, |disc| disc.transition(motion::SIDEBAR));
    let menu = menus::of_space(kit, id);
    let element = row()
        .key(("space", id.0))
        .size(slot, HEIGHT)
        .shrink(0.0)
        .role(Role::Tab)
        .label(name(view, space))
        .tooltip(name(view, space))
        .selected(current)
        .skip_tab(!current)
        .hover_group()
        .on_click(SpaceCommand::Switch(id).into())
        .context_menu(move || menu.open())
        .glide(motion::ROWS)
        .when_focus_visible(|s| s.border(2.0, colors.accent).radius(10.0))
        .when_dragged(|s| s.opacity(0.35))
        .child(under(kit, segment(view, index, slot)))
        .child(disc);
    landing(element, index, id, current, colors.accent)
}

/// The first light of the day, whatever the colour of the sky.
fn halo(near: f32) -> Shadow {
    Shadow {
        color: opaque(DAWN).alpha(0.85 * near),
        blur: 16.0,
        spread: 2.0,
        offset: [0.0, 0.0],
    }
}

fn name(view: &View<'_>, space: &Space) -> String {
    let workspace = view.state.workspace_of(view.window);
    let several = workspace.profiles().len() > 1;
    match workspace.profile(space.profile).filter(|_| several) {
        Some(profile) => view
            .words
            .sidebar_space_with_profile(&space.name, &profile.name)
            .into_owned(),
        None => space.name.clone(),
    }
}

/// The line under a space. It is continuous between spaces of one profile, and broken where
/// another begins: what is on the other side does not know the same sites.
fn segment(view: &View<'_>, index: usize, slot: f32) -> Range<f32> {
    const GAP: f32 = 4.0;
    let spaces = view.state.workspace_of(view.window).spaces();
    let profile = |index: usize| spaces.get(index).map(|space| space.profile);
    let own = profile(index);
    let broken = |other: Option<usize>| {
        let other = other.and_then(profile);
        other.is_some() && other != own
    };
    let left = if broken(index.checked_sub(1)) {
        GAP
    } else {
        0.0
    };
    let right = if broken(Some(index + 1)) { GAP } else { 0.0 };
    left..slot - right
}

/// The part of the line that belongs to a slot.
fn under(kit: &Kit, part: Range<f32>) -> Element {
    row()
        .absolute()
        .left(part.start)
        .bottom(LINE)
        .size(part.end - part.start, 1.0)
        .fill(line_color(kit))
        .ignore_pointer()
}

/// A space receives rows, which moves them there, and other spaces, which reorders them.
fn landing(element: Element, index: usize, id: SpaceId, current: bool, color: Color) -> Element {
    let element = element
        .draggable(DraggedSpace(id))
        .drop_line(move |carried: Carried<'_, DraggedSpace>, scene| {
            let bounds = carried.spot.bounds;
            let before = carried.spot.share().x < 0.5;
            let x = if before { bounds.x } else { bounds.right() };
            line(
                Area::new(x - 1.0, bounds.y + 8.0, 2.0, bounds.height - 8.0 - LINE),
                color,
                scene,
            );
        })
        .on_drop(move |carried: Carried<'_, DraggedSpace>| {
            let after = usize::from(carried.spot.share().x >= 0.5);
            SpaceCommand::Move {
                space: carried.payload.0,
                index: index + after,
            }
            .into()
        });
    if current {
        return element;
    }
    element
        .drop_line(move |carried: Carried<'_, DraggedItems>, scene| {
            let bounds = carried.spot.bounds;
            let area = Area::new(
                bounds.x + (bounds.width - SUN) / 2.0 - 1.0,
                bounds.bottom() - LINE - SUN,
                SUN + 2.0,
                SUN + 2.0,
            );
            outline(area, SUN, color, scene);
        })
        .on_drop(move |carried: Carried<'_, DraggedItems>| {
            TabCommand::MoveToSpace {
                items: carried.payload.0.clone(),
                space: id,
            }
            .into()
        })
        .on_carried_rest::<DraggedItems>(SPRING, SpaceCommand::Switch(id).into())
}

fn every_space(kit: &Kit) -> Element {
    let label = kit.words.sidebar_all_spaces();
    let line = under(kit, 0.0..SLOTS.start);
    let button = icon_button(&kit.tokens, "dots", label);
    let kit = kit.clone();
    let button = button
        .key("every-space")
        .square(SLOTS.start)
        .margin_bottom(LINE + 1.0)
        .popup(move || {
            let spaces = kit.spaces.iter().map(|space| {
                MenuItem::new(
                    space.name.clone(),
                    Command::from(SpaceCommand::Switch(space.id)),
                )
                .checked(space.id == kit.space)
            });
            menu(&kit.tokens, spaces)
        });
    row()
        .margin_left(-6.0)
        .shrink(0.0)
        .child(line)
        .child(button)
}

fn library(kit: &Kit) -> Element {
    let label = action(ids::LIBRARY).map(|action| kit.words.action(action.label_key, None));
    icon_button(&kit.tokens, "library", label.unwrap_or_default())
        .key("library")
        .square(BUTTON)
        .margin_bottom(LINE)
        .on_click(LibraryCommand::Open(LibrarySection::Archive).into())
}

fn new_space(kit: &Kit) -> Element {
    icon_button(&kit.tokens, "plus", kit.words.new_space())
        .key("new-space")
        .square(BUTTON)
        .margin_bottom(LINE)
        .on_click(SpaceCommand::StartCreating.into())
}
