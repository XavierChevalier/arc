//! Tells that a site is not shown at its natural size, and brings it back to it.

use super::toolbar::explained;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_domain::ids::TabId;
use solstice_domain::page::{is_zoomed, zoom_percent};
use solstice_domain::shortcuts::ids;
use solstice_ui::prelude::*;

const HEIGHT: f32 = 20.0;

/// For the end of an address. `None` at the natural size, and when there is no page to see.
pub(crate) fn badge(view: &View<'_>, tab: TabId) -> Option<Element> {
    let page = &view.state.page(tab)?.page;
    let factor = view.state.zoom(tab);
    if !is_zoomed(factor) || page.is_blank() || page.is_broken() {
        return None;
    }
    let colors = view.tokens().colors;
    let percentage = view.words.percentage(&zoom_percent(factor).to_string());
    let label = view.words.page_zoomed(&percentage);
    let badge = row()
        .key("zoom")
        .height(HEIGHT)
        .shrink(0.0)
        .centered()
        .padding_x(6.0)
        .radius(HEIGHT / 2.0)
        .role(Role::Button)
        .label(label.clone())
        .tooltip(label.clone())
        .cursor(Cursor::Default)
        .fill(colors.hover)
        .color(colors.text)
        .transition(motion::TOUCH)
        .presence(Presence::fade(), motion::FADE)
        .when_hovered(|s| s.fill(colors.pressed))
        .when_pressed(|s| s.scale(0.96))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(Command::Page(tab, PageCommand::ResetZoom))
        .child(text(percentage).font(11.0, 14.0).weight(600).single_line());
    Some(explained(view, badge, &label, ids::ZOOM_RESET))
}
