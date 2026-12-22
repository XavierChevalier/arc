//! The thin line at the foot of the sidebar on which the icons of the spaces rest. The space on
//! screen rises above it like a sun, and lights it.

mod line;
mod sight;
mod sun;

use super::kit::Kit;
use super::spaces::as_edited;
use super::strip::Strip;
use crate::Element;
use crate::view::View;
use line::Ground;
use sight::Sight;
use solstice_application::Command;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_application::state::WindowKind;
use solstice_domain::shortcuts::{action, ids};
use solstice_ui::controls::{MenuItem, icon_button, menu};
use solstice_ui::prelude::*;
use std::ops::Range;

const HEIGHT: f32 = 46.0;
/// How far the line is from the bottom.
const LINE: f32 = 5.0;
const SLOTS: Range<f32> = 24.0..36.0;
const BUTTON: f32 = 26.0;

pub(super) fn view(view: &View<'_>, kit: &Kit, strip: Strip, width: f32) -> Element {
    let private = view.window.kind == WindowKind::Private;
    let spaces = view.state.workspace_of(view.window).spaces();
    let room = width - 2.0 * BUTTON;
    let sight = Sight::new(spaces.len(), strip.position, (room / SLOTS.start) as usize);
    let hidden = sight.slots < spaces.len();
    let slots = sight.slots + usize::from(hidden);
    let slot = (room / slots.max(1) as f32).clamp(SLOTS.start, SLOTS.end);
    let breaks = (1..spaces.len()).filter(|index| {
        let profile = |index: usize| spaces.get(index).map(|space| space.profile);
        profile(*index) != profile(index - 1)
    });
    let ground = Ground {
        span: BUTTON..width - BUTTON,
        start: (width - slot * slots as f32) / 2.0,
        slot,
        sight,
        breaks: breaks.collect(),
    };
    let colors = kit.tokens.colors;
    let suns = sight.around().filter_map(|index| {
        let space = as_edited(view, spaces.get(index)?);
        let place = sun::Place { index, slot, sight };
        Some(sun::view(view, kit, strip, place, &space))
    });
    let suns = row()
        .key("spaces")
        .size(slot * sight.slots as f32, HEIGHT)
        .shrink(0.0)
        .role(Role::TabList)
        .label(view.words.sidebar_spaces())
        .arrow_keys(ArrowKeys::HORIZONTAL)
        .children(suns);
    row()
        .key("horizon")
        .height(HEIGHT)
        .shrink(0.0)
        .align(Align::End)
        .children(line::view(
            ground,
            strip,
            colors.text_muted.alpha(0.5),
            colors.accent,
        ))
        .child(library(kit))
        .child(spacer())
        .child(suns)
        .children(hidden.then(|| every_space(kit, slot)))
        .child(spacer())
        .child(if private {
            row().width(BUTTON).shrink(0.0)
        } else {
            new_space(kit)
        })
}

/// Those that the line has no room for.
fn every_space(kit: &Kit, slot: f32) -> Element {
    let button = icon_button(&kit.tokens, "dots", kit.words.sidebar_all_spaces());
    let kit = kit.clone();
    let button = button
        .key("every-space")
        .square(SLOTS.start)
        .margin_bottom(LINE + 2.0)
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
    row().width(slot).shrink(0.0).centered().child(button)
}

fn library(kit: &Kit) -> Element {
    let label = action(ids::LIBRARY).map(|action| kit.words.action(action.label_key, None));
    icon_button(&kit.tokens, "library", label.unwrap_or_default())
        .key("library")
        .square(BUTTON)
        .margin_bottom(LINE + 2.0)
        .on_click(LibraryCommand::Open(LibrarySection::Archive).into())
}

fn new_space(kit: &Kit) -> Element {
    icon_button(&kit.tokens, "plus", kit.words.new_space())
        .key("new-space")
        .square(BUTTON)
        .margin_bottom(LINE + 2.0)
        .on_click(SpaceCommand::StartCreating.into())
}
