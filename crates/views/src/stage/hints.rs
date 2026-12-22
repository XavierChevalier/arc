//! What the page says about the place under the pointer.

use super::lettering;
use crate::Element;
use crate::view::View;
use solstice_domain::ids::TabId;
use solstice_domain::web_address::display_address;
use solstice_ui::controls::panel;
use solstice_ui::motion;
use solstice_ui::prelude::*;

/// Where the link under the pointer leads.
pub(super) fn link(view: &View<'_>, tab: TabId) -> Option<Element> {
    let url = view.state.page(tab)?.page.hovered_link.as_deref()?;
    let address = lettering::code(view.tokens(), display_address(url));
    let bubble = panel(view.tokens())
        .key("link")
        .absolute()
        .left(8.0)
        .bottom(8.0)
        .max_width(percent(70.0))
        .padding_x(9.0)
        .padding_y(4.0)
        .radius(8.0)
        .ignore_pointer()
        .presence(Presence::fade().slide(0.0, 6.0), motion::PANELS)
        .child(address.truncate_middle());
    Some(bubble)
}
