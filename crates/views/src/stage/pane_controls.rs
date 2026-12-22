//! The notch at the top of a pane, there while the pointer is over the pane, which unfolds into its
//! controls; and the mark of the pane that has the attention.

use super::frames;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::Rect as Area;
use solstice_domain::ids::TabId;
use solstice_domain::workspace::{Split, SplitAxis};
use solstice_ui::controls::icon_button;
use solstice_ui::motion;
use solstice_ui::prelude::*;

const FOLDED: [f32; 2] = [46.0, 11.0];
const UNFOLDED: [f32; 2] = [166.0, 36.0];

pub(super) fn focus(tab: TabId) -> Command {
    SplitCommand::FocusPane(tab).into()
}

pub(super) fn view(view: &View<'_>, split: &Split, tab: TabId) -> Element {
    let colors = view.tokens().colors;
    let notch = Corners([0.0, 0.0, 9.0, 9.0]);
    let grip = row()
        .size(22.0, 3.0)
        .radius(1.5)
        .fill(colors.text_muted.alpha(0.6))
        .transition(motion::TOUCH)
        .when_group_hovered(|s| s.opacity(0.0));
    let grip = row().absolute().inset(0.0).centered().child(grip);
    let controls = buttons(view, split, tab)
        .transition(motion::TOUCH)
        .opacity(0.0)
        .when_group_hovered(|s| s.opacity(1.0));
    let notch = row()
        .key("notch")
        .size(FOLDED[0], FOLDED[1])
        .corners(notch)
        .clip()
        .justify(Justify::Center)
        .align(Align::End)
        .fill(colors.panel)
        .transition(motion::ROWS)
        .when_group_hovered(|s| s.size(UNFOLDED[0], UNFOLDED[1]))
        .child(grip.ignore_pointer())
        .child(controls);
    let group = row()
        .hover_group()
        .role(Role::Toolbar)
        .label(view.words.pane_controls())
        .shadow(Shadow {
            color: colors.shadow,
            blur: 10.0,
            spread: -2.0,
            offset: [0.0, 2.0],
        })
        .corners(Corners([0.0, 0.0, 9.0, 9.0]))
        .transition(motion::TOUCH)
        .opacity(0.0)
        .when_group_hovered(|s| s.opacity(1.0))
        .child(notch);
    row()
        .key("pane-controls")
        .absolute()
        .top(0.0)
        .left(0.0)
        .right(0.0)
        .justify(Justify::Center)
        .child(group)
}

fn buttons(view: &View<'_>, split: &Split, tab: TabId) -> Element {
    let words = view.words;
    let index = split.panes.iter().position(|pane| *pane == tab);
    let index = index.unwrap_or_default();
    let (icons, names, turn) = match split.axis {
        SplitAxis::Row => (
            ["chevron-left", "chevron-right"],
            [words.pane_move_left(), words.pane_move_right()],
            ("split-down", words.pane_stack()),
        ),
        SplitAxis::Column => (
            ["chevron-up", "chevron-down"],
            [words.pane_move_up(), words.pane_move_down()],
            ("split-right", words.pane_side_by_side()),
        ),
    };
    let [before, after] = names;
    let control =
        |icon, label, command: Command| icon_button(view.tokens(), icon, label).on_click(command);
    // Places are counted before the pane leaves its own: right after the next one is two further.
    let to = |index| SplitCommand::MovePane { tab, index }.into();
    let is_last = index + 1 >= split.panes.len();
    row()
        .size(UNFOLDED[0], UNFOLDED[1])
        .shrink(0.0)
        .centered()
        .gap(2.0)
        .child(control(icons[0], before, to(index.saturating_sub(1))).disabled(index == 0))
        .child(control(icons[1], after, to(index + 2)).disabled(is_last))
        .child(control(
            turn.0,
            turn.1,
            SplitCommand::ToggleAxis(split.id).into(),
        ))
        .child(control(
            "pane-out",
            words.pane_detach(),
            SplitCommand::Detach(tab).into(),
        ))
        .child(control(
            "close",
            words.pane_close(),
            TabCommand::Close(tab.into()).into(),
        ))
}

/// A short ember line beside the pane that has the attention, outside of the page.
pub(super) fn mark(view: &View<'_>, split: &Split) -> Option<Element> {
    const LENGTH: f32 = 28.0;
    const THICKNESS: f32 = 3.0;
    /// Half way through the margin around the card.
    const AWAY: f32 = 5.5;
    let focused = view.state.active_tab(view.window)?;
    let index = split.panes.iter().position(|pane| *pane == focused)?;
    let pane = view.layout.panes.iter().find(|pane| pane.index == index)?;
    let (area, middle) = (pane.rect, pane.rect.center());
    let (key, area) = match split.axis {
        SplitAxis::Row => {
            let x = middle.x - LENGTH / 2.0;
            ("mark", Area::new(x, area.y - AWAY, LENGTH, THICKNESS))
        }
        SplitAxis::Column => {
            let y = middle.y - LENGTH / 2.0;
            (
                "mark-beside",
                Area::new(area.x - AWAY, y, THICKNESS, LENGTH),
            )
        }
    };
    let mark = row()
        // It slides along a margin, but does not fly over the pages from one to the other.
        .key(key)
        .radius(THICKNESS / 2.0)
        .fill(view.tokens().colors.accent)
        .decorative()
        .ignore_pointer()
        .transition(motion::ROWS)
        .presence(Presence::fade(), motion::FADE);
    Some(frames::placed_in(view.layout.card, mark, area))
}
