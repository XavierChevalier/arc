//! Light and dark, the shape of the window, how much things move.

use super::parts::{Group, Words, change, page, setting, switch_row};
use super::sketch::{self, Arrangement};
use crate::Element;
use crate::library::parts::body;
use crate::look::Look;
use crate::view::View;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::settings::SidebarSide;
use solstice_domain::theme::{Appearance, Palette, Scheme, SpaceTheme};
use solstice_ui::controls::segmented;
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let groups = [
        Group::new(words.settings_light())
            .hint(words.settings_light_hint())
            .row(light(view)),
        window(view),
        Group::new(words.settings_motion()).row(motion_row(view)),
    ];
    let groups = groups.map(|group| group.element(view));
    page(view, SettingsSection::Appearance, Vec::new(), groups)
}

/// Three small windows to choose from.
fn light(view: &View<'_>) -> Element {
    let words = view.words;
    let [day, night] = [Scheme::Light, Scheme::Dark].map(|scheme| look(view, scheme));
    let settings = &view.state.settings;
    let arrangement = Arrangement {
        side: settings.sidebar_side,
        toolbar: settings.show_toolbar,
    };
    let choices = [
        (
            Appearance::Auto,
            words.settings_light_auto(),
            sketch::both(&day, &night, arrangement),
        ),
        (
            Appearance::Light,
            words.settings_light_day(),
            sketch::window(&day, arrangement),
        ),
        (
            Appearance::Dark,
            words.settings_light_night(),
            sketch::window(&night, arrangement),
        ),
    ];
    let count = choices.len();
    let choices = choices
        .into_iter()
        .enumerate()
        .map(|(rank, (appearance, name, picture))| {
            choice(view, appearance, name, picture).position(rank + 1, count)
        });
    row()
        .role(Role::RadioGroup)
        .label(words.settings_light())
        .arrow_keys(ArrowKeys::GRID.choosing())
        .wrap()
        .justify(Justify::Center)
        .gap(8.0)
        .padding_x(6.0)
        .padding_y(10.0)
        .children(choices)
}

/// The space on screen, as it would be if it had no light of its own.
fn look(view: &View<'_>, scheme: Scheme) -> Look {
    let space = view
        .state
        .workspace_of(view.window)
        .space(view.window.space);
    let theme = space.map_or_else(SpaceTheme::default, |space| space.theme.clone());
    let theme = SpaceTheme {
        appearance: Appearance::Auto,
        ..theme
    };
    Look::new(Palette::new(&theme, scheme))
}

fn choice(view: &View<'_>, appearance: Appearance, name: Words, picture: Element) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let holds = view.state.settings.appearance == appearance;
    let (ring, ink) = if holds {
        (colors.accent, colors.text)
    } else {
        (colors.separator, colors.text_muted)
    };
    // Around the picture, with a little air between them.
    let framed = column()
        .padding(4.0)
        .radius(14.0)
        .border(2.0, if holds { ring } else { Color::TRANSPARENT })
        .transition(motion::TOUCH)
        .child(
            sketch::frame()
                .child(picture)
                .child(outline(colors.separator)),
        );
    let focus = tokens.shapes.focus_ring;
    column()
        .key(("light", appearance as u64))
        .role(Role::RadioButton)
        .label(name.clone())
        .checked(holds)
        .skip_tab(!holds)
        .align(Align::Center)
        .gap(6.0)
        .padding(6.0)
        .padding_bottom(9.0)
        .radius(12.0)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .when_pressed(|s| s.scale(0.985))
        .when_focus_visible(move |s| s.border(focus, colors.accent))
        .on_click(change(view, |s| s.appearance = appearance))
        .child(framed)
        .child(
            body(tokens, name)
                .color(ink)
                .weight(if holds { 600 } else { 400 }),
        )
}

/// Keeps a pale sky apart from a pale page.
fn outline(color: Color) -> Element {
    row().absolute().inset(0.0).radius(10.0).border(1.0, color)
}

fn window(view: &View<'_>) -> Group {
    let words = view.words;
    let settings = &view.state.settings;
    let sides = [
        (SidebarSide::Left, words.settings_side_left()),
        (SidebarSide::Right, words.settings_side_right()),
    ];
    let chosen = sides
        .iter()
        .position(|(side, _)| *side == settings.sidebar_side);
    let sides = sides.map(|(side, name)| (name, change(view, move |s| s.sidebar_side = side)));
    let title = words.settings_side();
    let side = segmented(
        &view.look.on_panel(),
        title.clone(),
        sides,
        chosen.unwrap_or_default(),
    );
    Group::new(words.settings_window())
        .row(setting(view, title, None, side))
        .row(switch_row(
            view,
            words.settings_toolbar(),
            words.settings_toolbar_hint(),
            settings.show_toolbar,
            change(view, |s| s.show_toolbar = !s.show_toolbar),
        ))
        .row(switch_row(
            view,
            words.settings_tidy_titles(),
            words.settings_tidy_titles_hint(),
            settings.tidy_tab_titles,
            change(view, |s| s.tidy_tab_titles = !s.tidy_tab_titles),
        ))
}

/// The system has the last word when it asks for less.
fn motion_row(view: &View<'_>) -> Element {
    let words = view.words;
    let imposed = view.state.system.reduced_motion;
    let hint = if imposed {
        words.settings_motion_reduced_by_system()
    } else {
        words.settings_reduce_motion_hint()
    };
    switch_row(
        view,
        words.settings_reduce_motion(),
        hint,
        view.state.reduced_motion(),
        change(view, |s| s.reduce_motion = !s.reduce_motion),
    )
    .disabled(imposed)
}
