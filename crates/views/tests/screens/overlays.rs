//! What floats above the stage.

mod coming;
mod confirm;
mod golden;
mod mini_player;
mod site_panel;
mod switcher;
pub(crate) mod toasts;

use crate::stage::situations::{on_page, on_window, preview, reading, two_panes};
use crate::support::{Screen, screen};
use solstice_application::features::permissions::SiteCommand;
use solstice_application::state::WindowKind;
use solstice_domain::ids::TabId;
use solstice_domain::page::FindState;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::scene::{Command as Painted, Rect, TextureId};
use solstice_ui::testing::role;

/// Where live pictures of a page are painted.
fn pictures_of(screen: &Screen, tab: TabId) -> Vec<Rect> {
    let painted = screen.scene().commands.iter();
    let pictures = painted.filter_map(|command| match command {
        Painted::Picture(picture) if picture.texture == TextureId::Page(tab.0) => {
            Some(picture.rect)
        }
        _ => None,
    });
    pictures.collect()
}

fn is_inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

/// Windows that show, together, every control drawn over a page or around it.
fn furnished_windows() -> Vec<Browser> {
    let (mut panes, tabs) = two_panes();
    on_page(&mut panes, tabs[0], |page| {
        page.find = Some(FindState::default());
    });
    let (mut mini, tab) = reading();
    on_window(&mut mini, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = Some(tab);
    });
    let (mut floating, _) = reading();
    preview(&mut floating, "https://recipes.example/", "Pastéis de nata");
    let mut about = site_panel::answered();
    about.send(SiteCommand::TogglePanel);
    let playing = mini_player::watching(true).0;
    let told = toasts::three_messages();
    vec![panes, mini, floating, about, playing, told]
}

#[test]
fn every_control_says_what_it_is() {
    let controls = [Role::Button, Role::Switch, Role::ComboBox, Role::Slider];
    for browser in furnished_windows() {
        let mut screen = screen(browser);
        screen.advance(1_000.0);
        for control in controls.map(|kind| screen.find_all(role(kind))).concat() {
            let place = control.bounds;
            assert!(
                !control.name.trim().is_empty(),
                "{place:?}\n{}",
                screen.dump()
            );
        }
    }
}
