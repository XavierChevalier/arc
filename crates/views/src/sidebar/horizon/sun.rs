//! A space on the horizon: an icon that rests on the line, or a sun above it.

use super::sight::Sight;
use super::{HEIGHT, LINE};
use crate::Element;
use crate::look::opaque;
use crate::sidebar::drag::{DraggedItems, line, outline};
use crate::sidebar::glyphs::glyph;
use crate::sidebar::kit::Kit;
use crate::sidebar::menus;
use crate::sidebar::strip::Strip;
use crate::view::View;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::SpaceId;
use solstice_domain::theme::brand::DAWN;
use solstice_domain::workspace::Space;
use solstice_ui::Lift;
use solstice_ui::prelude::*;

/// Diameter of the sun.
const SUN: f32 = 26.0;
/// How far the sun climbs.
const RISE: f32 = 6.0;
/// A glyph is smaller than the sun: this puts its foot on the line.
const REST: f32 = 6.0;
/// How long something must be held over a space before the window goes there.
const SPRING: f64 = 700.0;

/// A space being moved along the horizon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DraggedSpace(SpaceId);

/// Where a space is on the line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub index: usize,
    /// Width of a slot.
    pub slot: f32,
    pub sight: Sight,
}

pub(super) fn view(
    view: &View<'_>,
    kit: &Kit,
    strip: Strip,
    place: Place,
    space: &Space,
) -> Element {
    let Place { index, slot, sight } = place;
    let share = sight.share(index);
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
        .transition(strip.motion())
        .when(near < 0.5, |disc| {
            disc.when_group_hovered(|s| s.opacity(0.95).offset(0.0, REST - 2.0))
        })
        .child(glyph(&space.icon, 16.0));
    let menu = menus::of_space(kit, id);
    let element = row()
        .key(("space", id.0))
        .absolute()
        .left(sight.slot_of(index) * slot)
        .size(slot, HEIGHT)
        .opacity(share)
        .transition_of(
            [Property::Inset, Property::Width, Property::Opacity],
            strip.motion(),
        )
        .role(Role::Tab)
        .label(name(view, space))
        .tooltip(name(view, space))
        .selected(current)
        .skip_tab(!current)
        .hover_group()
        .on_click(SpaceCommand::Switch(id).into())
        .when_focus_visible(|s| s.border(2.0, colors.accent).radius(10.0))
        .when_dragged(|s| s.opacity(0.35))
        .child(disc)
        // Beyond the end of the line, it is not there for anybody.
        .when(share <= 0.0, |sun| {
            sun.disabled(true).decorative().ignore_pointer()
        })
        // A private window has a space of its own, which nobody edits.
        .when(view.window.kind != WindowKind::Private, |sun| {
            sun.context_menu(move || menu.open())
        });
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

/// A space receives rows, which moves them there, and other spaces, which reorders them.
fn landing(element: Element, index: usize, id: SpaceId, current: bool, color: Color) -> Element {
    let element = element
        .draggable(DraggedSpace(id))
        // A sun needs no ground.
        .lift(Lift::default())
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
