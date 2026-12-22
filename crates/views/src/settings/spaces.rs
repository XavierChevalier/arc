//! The spaces, the profiles they use, and what new ones start from.

use super::general::ARCHIVE_DELAYS;
use super::order::{Place, carried, handle, steps};
use super::parts::{Group, change, line, page, setting, words};
use super::profiles;
use crate::Element;
use crate::look::Look;
use crate::sidebar::glyph;
use crate::view::View;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::ids::SpaceId;
use solstice_domain::theme::Palette;
use solstice_domain::workspace::Space;
use solstice_ui::controls::{ButtonLook, MenuItem, button, icon_button, menu, select, with_icon};
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let tokens = &view.look.on_panel();
    let spaces = view.state.workspace.spaces();
    let create = button(tokens, ButtonLook::Plain, words.settings_new_space())
        .on_click(SpaceCommand::StartCreating.into());
    let rows = spaces.iter().enumerate();
    let rows = rows.map(|(rank, space)| row_of(view, space, [rank, spaces.len()]));
    let groups = [
        Group::new(words.settings_spaces_title())
            .tool(with_icon(tokens, create, "plus"))
            .rows(rows),
        profiles::group(view),
        Group::new(words.settings_when_creating())
            .row(profile_of_new_spaces(view))
            .row(delay_of_new_profiles(view)),
    ];
    let groups = groups.map(|group| group.element(view));
    page(view, SettingsSection::Spaces, Vec::new(), groups)
}

const PLACE: Place<SpaceId> = |space, index| SpaceCommand::Move { space, index }.into();

fn row_of(view: &View<'_>, space: &Space, [rank, count]: [usize; 2]) -> Element {
    let tokens = &view.look.on_panel();
    let texts = view.words;
    let workspace = &view.state.workspace;
    let profile = workspace.profile(space.profile);
    let profile = profile.map_or("", |profile| profile.name.as_str());
    let hint = texts.settings_space_content(profile, workspace.tab_count_of(space.id));
    let edit: solstice_application::Command = SpaceCommand::StartEditing(space.id).into();
    let pencil = icon_button(tokens, "edit", texts.settings_edit(&space.name));
    let row = line()
        .key(("space", space.id.0))
        .gap_x(12.0)
        .when(count > 1, |row| row.child(handle(tokens.colors.text_muted)))
        .child(sky(view, space))
        .child(words(tokens, space.name.clone().into(), Some(hint)).fill_space())
        .child(
            row()
                .gap(2.0)
                .child(pencil.on_click(edit))
                .child(more(view, space, [rank, count])),
        );
    if count < 2 {
        return row;
    }
    carried(row, rank, space.id, PLACE, tokens.colors.accent)
}

fn more(view: &View<'_>, space: &Space, place: [usize; 2]) -> Element {
    let (tokens, texts, id) = (view.look.on_panel(), view.words, space.id);
    icon_button(&tokens, "dots", texts.settings_more_about(&space.name)).popup(move || {
        let mut items = Vec::from(steps(texts, place, id, PLACE));
        // The last space cannot go: there would be nowhere to browse.
        let delete = MenuItem::new(
            texts.settings_delete_space(),
            SpaceCommand::Delete(id).into(),
        )
        .icon("trash")
        .danger()
        .disabled(place[1] < 2);
        items.extend([MenuItem::separator(), delete]);
        menu(&tokens, items)
    })
}

/// The icon of a space on a piece of its sky.
fn sky(view: &View<'_>, space: &Space) -> Element {
    let look = Look::new(Palette::new(&space.theme, view.state.scheme()));
    row()
        .square(34.0)
        .shrink(0.0)
        .centered()
        .radius(17.0)
        .fill(look.sky())
        .border(1.0, view.tokens().colors.separator)
        .color(look.tokens.colors.text)
        .child(glyph(&space.icon, 18.0))
        .decorative()
}

fn profile_of_new_spaces(view: &View<'_>) -> Element {
    let words = view.words;
    let profiles = view.state.workspace.profiles();
    let current = view.state.settings.default_profile;
    let known = std::iter::once((None, words.settings_profile_current())).chain(
        profiles
            .iter()
            .map(|it| (Some(it.id), it.name.clone().into())),
    );
    let known: Vec<_> = known.collect();
    let chosen = known.iter().position(|(profile, _)| *profile == current);
    let choices = known
        .into_iter()
        .map(|(profile, name)| (name, change(view, |s| s.default_profile = profile)));
    let title = words.settings_profile_of_spaces();
    let control = select(&view.look.on_panel(), title.clone(), choices, chosen, "");
    setting(
        view,
        title,
        Some(words.settings_profile_of_spaces_hint()),
        control,
    )
}

fn delay_of_new_profiles(view: &View<'_>) -> Element {
    let words = view.words;
    let current = view.state.settings.default_archive_after;
    let chosen = ARCHIVE_DELAYS.iter().position(|delay| *delay == current);
    let choices = ARCHIVE_DELAYS.map(|delay| {
        let command = change(view, |s| s.default_archive_after = delay);
        (words.archive_after(delay), command)
    });
    let title = words.settings_archive_of_profiles();
    let control = select(&view.look.on_panel(), title.clone(), choices, chosen, "");
    setting(
        view,
        title,
        Some(words.settings_archive_of_profiles_hint()),
        control,
    )
}
