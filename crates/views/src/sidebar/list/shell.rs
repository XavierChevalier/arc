//! What tabs, splits and folders have in common.

use super::plan::{Line, SLOT};
use crate::Element;
use crate::sidebar::drag::{DraggedItems, in_hand};
use crate::sidebar::kit::Kit;
use crate::sidebar::menus::Menu;
use crate::sidebar::parts::{raised, rename_field, step};
use solstice_application::Command;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_domain::layout::{FOLDER_INDENT, ROW_HEIGHT, ROW_RADIUS, SELECTION_BAR};
use solstice_ui::prelude::*;

/// Space before the picture of a row.
const PADDING: f32 = 9.0;
/// The middle of a picture: guides come down from there.
const MIDDLE: f32 = PADDING + 9.0;

/// The surface of a row. The caller fills it, and says what a click does.
pub(super) fn surface(kit: &Kit, line: &Line, item: ItemId, menu: Menu) -> Element {
    let colors = kit.tokens.colors;
    let shown = line.is_on_screen();
    let selected = kit.selects(item);
    let rest = match (shown, selected) {
        (true, _) => colors.selected,
        (false, true) => colors.accent.alpha(0.18),
        (false, false) => Color::TRANSPARENT,
    };
    let bar = shown.then(|| ember(colors.accent));
    let surface = row()
        .key("surface")
        .height(ROW_HEIGHT)
        .grow(1.0)
        .min_width(0.0)
        .padding_left(PADDING)
        .padding_right(6.0)
        .gap(8.0)
        .radius(ROW_RADIUS)
        .fill(rest)
        .role(Role::TreeItem)
        .level(u32::try_from(line.depth).unwrap_or_default() + 1)
        .selected(shown || selected)
        // One stop for the whole list; the arrows do the rest.
        .skip_tab(!shown)
        .hover_group()
        .transition(motion::TOUCH)
        .when(shown, |row| row.shadow(raised(&kit.tokens)))
        .when(!shown, |row| {
            row.when_hovered(|s| {
                s.fill(if selected {
                    colors.accent.alpha(0.26)
                } else {
                    colors.hover
                })
            })
        })
        .when_pressed(|s| s.scale(0.985))
        .when_dragged(|s| s.opacity(0.35))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .draggable(DraggedItems::with(kit, item))
        .lift(in_hand(&kit.tokens))
        .context_menu(move || menu.open())
        .children(bar);
    // Letters belong to the name while it is being typed.
    surface.when(!line.renaming, |row| {
        row.on_double_click(SidebarCommand::StartRenaming(Renaming::Item(item)).into())
            .on_key(
                Key::Function(2),
                SidebarCommand::StartRenaming(Renaming::Item(item)).into(),
            )
            .on_key(Key::Delete, TabCommand::Close(item).into())
            .on_key((Modifiers::ALT, Key::ArrowUp), step(item, false))
            .on_key((Modifiers::ALT, Key::ArrowDown), step(item, true))
    })
}

/// Puts the surface at its depth, next to the lines that come down from the folders around.
pub(super) fn indented(kit: &Kit, line: &Line, surface: Element) -> Element {
    let guides = (0..line.depth).map(|level| {
        column()
            .absolute()
            .left(level as f32 * FOLDER_INDENT + MIDDLE - 3.5)
            .top(0.0)
            .width(1.0)
            .height(SLOT)
            .fill(kit.tokens.colors.separator)
            .ignore_pointer()
    });
    row()
        .full_width()
        .padding_left(line.depth as f32 * FOLDER_INDENT)
        .children(guides)
        .child(surface)
}

/// The mark of what is on screen, at the leading edge.
fn ember(color: Color) -> Element {
    column()
        .key("ember")
        .absolute()
        .left(0.0)
        .top((ROW_HEIGHT - 16.0) / 2.0)
        .size(SELECTION_BAR, 16.0)
        .radius(SELECTION_BAR / 2.0)
        .fill(color)
        .presence(Presence::fade().scale(0.2), motion::ROWS)
        .ignore_pointer()
}

/// A click goes to the row, or picks it along with others.
pub(super) fn pick(
    kit: &Kit,
    item: ItemId,
    otherwise: Command,
) -> impl Fn(Click) -> Command + use<> {
    let kit = kit.clone();
    move |click| {
        if click.modifiers.shift {
            SidebarCommand::SelectTo(item).into()
        } else if kit.picks_one_more(click.modifiers) {
            SidebarCommand::ToggleSelected(item).into()
        } else {
            otherwise.clone()
        }
    }
}

/// The title, or the place to type another one.
pub(super) fn title(kit: &Kit, line: &Line, item: ItemId, name: &str) -> Element {
    if line.renaming {
        let label = kit.words.sidebar_rename_field();
        return rename_field(&kit.tokens, label, name, move |name| {
            TabCommand::Rename { item, name }.into()
        });
    }
    text(name.to_owned()).truncate().fill_space()
}
