//! Every board, with a small picture of what is on it.

use super::cards::{Action, Card, edited, grid, picture_size};
use super::parts;
use crate::Element;
use crate::boards::{shown_name, thumbnail};
use crate::view::View;
use solstice_application::features::boards::{BoardCommand, BoardSession};
use solstice_application::internal_page::LibrarySection;
use solstice_domain::geometry::Size;
use solstice_ui::controls::{ButtonLook, button, with_icon};

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let look = button(view.tokens(), ButtonLook::Primary, words.make_board());
    let create = with_icon(view.tokens(), look, "plus")
        .key("create")
        .on_click(BoardCommand::Create.into());
    let mut boards: Vec<_> = view.state.boards.iter().collect();
    let content = if boards.is_empty() {
        let (title, hint) = (words.no_boards(), words.boards_explained());
        parts::empty_page(view, "board", title, hint)
    } else {
        boards.sort_by_key(|(id, session)| std::cmp::Reverse((session.updated_at(), *id)));
        let size = picture_size(view, LibrarySection::Boards);
        let cards = boards
            .into_iter()
            .map(|(_, session)| card(view, session, size));
        grid(view, size, cards.collect())
    };
    parts::page(view, words.library_boards(), vec![create], content)
}

fn card(view: &View<'_>, session: &BoardSession, size: Size) -> Card {
    let (board, words) = (session.board(), view.words);
    let act = |icon, label, command: BoardCommand| Action {
        icon,
        label,
        danger: matches!(command, BoardCommand::Delete(_)),
        command: command.into(),
    };
    Card {
        key: board.id.0,
        name: shown_name(view, board),
        edited: edited(view, session.updated_at()),
        content: thumbnail(view, board, size),
        open: BoardCommand::Open(board.id).into(),
        actions: vec![
            act(
                "copy",
                words.duplicate_board(),
                BoardCommand::Duplicate(board.id),
            ),
            act(
                "trash",
                words.delete_board(),
                BoardCommand::Delete(board.id),
            ),
        ],
    }
}
