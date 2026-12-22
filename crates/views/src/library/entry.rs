//! A page that was visited or closed: when, which one, where, and what can be done with it.

use super::parts::{self, SiteIcon};
use crate::Element;
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) const HEIGHT: f32 = 36.0;

/// What a row says.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub time: String,
    pub icon: SiteIcon,
    pub title: String,
    pub site: String,
    /// What a click does, for assistive technologies and the tooltip.
    pub action: Cow<'static, str>,
}

/// The row. `open` makes the page itself react, `notes` are at the other end, where `controls`
/// replace them under the pointer.
pub(super) fn row_of(
    tokens: &Tokens,
    entry: &Entry,
    open: impl FnOnce(Element) -> Element,
    notes: Vec<Element>,
    controls: Vec<Element>,
) -> Element {
    let colors = tokens.colors;
    let time = parts::detail(tokens, entry.time.clone())
        .width(36.0)
        .shrink(0.0)
        .text_align(TextAlign::End);
    let title = parts::body(tokens, entry.title.clone())
        .truncate()
        .shrink(1.0);
    let site = parts::detail(tokens, entry.site.clone())
        .truncate()
        .shrink(4.0)
        .min_width(48.0);
    let page = row()
        .key("page")
        .role(Role::Link)
        .label(entry.title.clone())
        .description(format!("{}, {}", entry.site, entry.time))
        .fill_space()
        .full_height()
        .gap(10.0)
        .padding_x(parts::INDENT)
        .radius(9.0)
        .cursor(Cursor::Pointer)
        .tooltip(entry.action.clone())
        .child(time)
        .child(entry.icon.element(18.0).margin_left(4.0))
        .child(title)
        .child(site)
        .child(spacer())
        .children(notes.into_iter().map(parts::at_rest));
    let page = parts::focus_ring(tokens, open(page));
    let controls = row().absolute().right(3.0).top(3.0).gap(2.0).children(
        controls
            .into_iter()
            .map(|control| parts::on_demand(tokens, control)),
    );
    row()
        .role(Role::ListItem)
        .label(entry.title.clone())
        .hover_group()
        .height(HEIGHT)
        .radius(9.0)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .child(page)
        .child(controls)
}
