//! The picture, and what to do with it.

use super::{cancel, divider, strip};
use crate::boards::shown_name;
use crate::images::ImageKey;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::capture::{CaptureCommand, Picture};
use solstice_domain::geometry::Size;
use solstice_ui::controls::{ButtonLook, MenuItem, button, menu, with_icon};
use solstice_ui::prelude::*;
use solstice_ui::scene::Shadow;

/// Kept around the picture, for the buttons and for the window to show.
const AROUND: Size = Size {
    width: 160.0,
    height: 210.0,
};
/// Until the picture is there.
const PLACE: Size = Size {
    width: 480.0,
    height: 300.0,
};

pub(super) fn view(view: &View<'_>, taken: &Picture) -> Element {
    column()
        .key("taken")
        .full()
        .centered()
        .gap(18.0)
        .padding(24.0)
        .fill(view.tokens().colors.scrim)
        .child(preview(view, taken))
        .child(actions(view))
}

fn preview(view: &View<'_>, taken: &Picture) -> Element {
    let colors = view.tokens().colors;
    let known = view.images.picture(&ImageKey::Capture(taken.id));
    let window = view.window.size;
    let room = Size::new(
        (window.width - AROUND.width).max(200.0),
        (window.height - AROUND.height).max(120.0),
    );
    let (sheet, size) = known.map_or_else(
        || (row(), PLACE),
        |known| (picture(known.texture), fitted(known.size, room)),
    );
    let sheet = sheet
        .size(size.width, size.height)
        .shrink(0.0)
        .role(Role::Image)
        .label(view.words.captured_picture());
    column()
        .key("picture")
        .shrink(0.0)
        // A long page is looked at by scrolling: whole, it would be a thread.
        .max_height(room.height)
        .scroll_y()
        .radius(10.0)
        .fill(colors.surface)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 40.0,
            spread: 0.0,
            offset: [0.0, 14.0],
        })
        .child(sheet)
        .enter(Presence::fade().scale(0.94), motion::PANELS)
}

/// As large as there is room for, but never larger than the picture. Tall ones overflow.
fn fitted(picture: Size, room: Size) -> Size {
    /// How narrow a picture may become.
    const READABLE: f32 = 420.0;
    let (width, height) = (picture.width.max(1.0), picture.height.max(1.0));
    let whole = (room.width / width).min(room.height / height).min(1.0);
    let readable = (READABLE.min(room.width) / width).min(1.0);
    let scale = whole.max(readable);
    Size::new((width * scale).round(), (height * scale).round())
}

fn actions(view: &View<'_>) -> Element {
    let (tokens, words) = (view.tokens(), view.words);
    let action = |key, glyph, label, look| {
        with_icon(tokens, button(tokens, look, label), glyph).key(key)
    };
    let save = CaptureCommand::Save {
        utc_offset_minutes: view.utc_offset_minutes,
    };
    strip(view)
        .child(
            action("copy", "copy", words.copy_picture(), ButtonLook::Primary)
                .autofocus()
                .on_click(CaptureCommand::Copy.into()),
        )
        .child(
            action("save", "download", words.save_picture(), ButtonLook::Quiet)
                .on_click(save.into()),
        )
        .child(
            action("board", "board", words.add_to_board(), ButtonLook::Quiet)
                .popup(boards(view)),
        )
        .child(divider(view))
        .child(cancel(view))
        .enter(Presence::fade().slide(0.0, 10.0), motion::PANELS)
}

/// A new board, or one of those that changed last.
fn boards(view: &View<'_>) -> impl Fn() -> Element + 'static {
    const AT_MOST: usize = 8;
    let mut known: Vec<_> = view.state.boards.iter().collect();
    known.sort_by_key(|(id, session)| std::cmp::Reverse((session.updated_at(), *id)));
    let known: Vec<_> = known
        .into_iter()
        .take(AT_MOST)
        .map(|(id, session)| (id, shown_name(view, session.board())))
        .collect();
    let (tokens, new) = (*view.tokens(), view.words.make_board());
    move || {
        let add = |board| Command::from(CaptureCommand::AddToBoard(board));
        let new = MenuItem::new(new.clone(), add(None)).icon("plus");
        let between = (!known.is_empty()).then(MenuItem::separator);
        let known = known
            .iter()
            .map(|(id, name)| MenuItem::new(name.clone(), add(Some(*id))).icon("board"));
        menu(&tokens, [new].into_iter().chain(between).chain(known))
    }
}
