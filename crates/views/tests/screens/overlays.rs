//! What floats above the stage.

mod confirm;
mod golden;
mod mini_player;
mod site_panel;
mod switcher;
mod toasts;

use crate::support::Screen;
use solstice_domain::ids::TabId;
use solstice_ui::scene::{Command as Painted, Rect, TextureId};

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
