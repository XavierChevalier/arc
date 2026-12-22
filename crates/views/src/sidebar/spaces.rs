//! The spaces, side by side: the window looks at one, fingers slide them.

use super::kit::Kit;
use super::strip::Strip;
use super::{heading, list};
use crate::Element;
use crate::view::View;
use solstice_application::state::Overlay;
use solstice_domain::workspace::Space;
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// Between two neighbours, when both are in sight.
const GAP: f32 = 8.0;
/// As long as the strip takes to go to the next space.
const LEAVING: motion::Motion = motion::Motion::Tween { millis: 320.0 };

pub(super) fn view(view: &View<'_>, kit: &Kit, strip: Strip, width: f32) -> Element {
    let spaces = view.state.workspace_of(view.window).spaces();
    let panels = spaces.iter().enumerate().map(|(index, space)| {
        // Out of sight, a space is an empty place: it only says where it would come from.
        let content = (strip.nearness(index) > 0.0).then(|| {
            column()
                .key("content")
                .full()
                .gap(4.0)
                .enter(Presence::fade(), motion::FADE)
                // It stays while it slides away.
                .exit(Presence::fade(), LEAVING)
                .child(heading::view(view, kit, &as_edited(view, space), width))
                .child(list::view(view, kit, space, width))
        });
        column()
            .key(("space", space.id.0))
            .absolute()
            .top(0.0)
            .bottom(0.0)
            .left(0.0)
            .width(width)
            // However far it is, a space waits just out of sight: going to it takes one step, and
            // does not cross an empty sidebar.
            .offset(strip.distance(index).clamp(-1.0, 1.0) * (width + GAP), 0.0)
            .transition_of([Property::Offset], strip.motion())
            .children(content)
    });
    column()
        .key("spaces")
        .full_width()
        .grow(1.0)
        .basis(0.0)
        .min_height(0.0)
        .clip()
        .children(panels)
}

/// The space with the name, the icon and the profile it would have if what the editor holds were
/// saved now: like the colours of the window, they are seen before they are chosen.
pub(super) fn as_edited<'a>(view: &View<'_>, space: &'a Space) -> Cow<'a, Space> {
    let Some(Overlay::SpaceEditor(draft)) = &view.window.overlay else {
        return Cow::Borrowed(space);
    };
    if draft.space != Some(space.id) || draft.name.trim().is_empty() {
        return Cow::Borrowed(space);
    }
    let mut edited = space.clone();
    edited.name.clone_from(&draft.name);
    edited.icon.clone_from(&draft.icon);
    edited.profile = draft.profile;
    Cow::Owned(edited)
}
