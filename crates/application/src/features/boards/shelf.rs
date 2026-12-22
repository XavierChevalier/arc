//! Boards as documents: making, opening, naming, copying and deleting them.

use super::session::BoardSession;
use super::{BoardCommand, images};
use crate::core::Context;
use crate::features::{documents, tabs};
use crate::internal_page::InternalPage;
use crate::ports::vocabulary::Text;
use crate::state::Question;
use solstice_domain::canvas::{Board, Viewport};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;

pub(super) fn create(ctx: &mut Context<'_>) -> BoardId {
    let id: BoardId = ctx.state.ids.allocate();
    let name = unused_name(ctx, &ctx.text(&Text::NewBoard));
    // Paper as light as everything around it.
    let is_dark = ctx
        .window()
        .is_some_and(|window| ctx.state.wants_dark_pages(window));
    let board = Board {
        id,
        name,
        background: if is_dark { brand::INK } else { brand::FROST },
        shapes: Vec::new(),
        updated_at: ctx.now,
    };
    ctx.state.boards.insert(id, BoardSession::new(board));
    id
}

pub(super) fn open(ctx: &mut Context<'_>, id: BoardId) {
    if ctx.state.boards.get(id).is_none() {
        return;
    }
    tabs::show_internal(ctx, InternalPage::Board(id));
    let view = super::canvas_size(ctx, id);
    if let Some(session) = ctx.state.boards.get_mut_unsaved(id)
        && session.viewport == Viewport::default()
    {
        // Seen for the first time since the start.
        session.show_all(view);
    }
}

pub(super) fn rename(ctx: &mut Context<'_>, id: BoardId, name: String) {
    let now = ctx.now;
    let is_new = |session: &BoardSession| session.board().name != name;
    if !ctx.state.boards.get(id).is_some_and(is_new) {
        return;
    }
    if let Some(session) = ctx.state.boards.get_mut(id) {
        session.editor.rename(name, now);
    }
}

pub(super) fn duplicate(ctx: &mut Context<'_>, id: BoardId) {
    let Some(original) = ctx.state.boards.get(id) else {
        return;
    };
    let original = original.board().clone();
    let copy = Board {
        id: ctx.state.ids.allocate(),
        name: unused_name(ctx, &shown_name(ctx, id)),
        updated_at: ctx.now,
        ..original
    };
    ctx.state.boards.insert(copy.id, BoardSession::new(copy));
}

pub(super) fn delete(ctx: &mut Context<'_>, id: BoardId) {
    let Some(session) = ctx.state.boards.get(id) else {
        return;
    };
    if session.board().shapes.is_empty() {
        erase(ctx, id);
        return;
    }
    let name = shown_name(ctx, id);
    ctx.confirm(Question::DeleteBoard { name }, BoardCommand::Erase(id));
}

pub(super) fn erase(ctx: &mut Context<'_>, id: BoardId) {
    if ctx.state.boards.remove(id).is_some() {
        documents::close(ctx, InternalPage::Board(id));
        images::clean_images(ctx);
    }
}

/// The name of a board, or a stand-in while the user retypes it.
pub(crate) fn shown_name(ctx: &Context<'_>, id: BoardId) -> String {
    let session = ctx.state.boards.get(id);
    let name = session.map(|session| session.board().name.trim());
    name.filter(|name| !name.is_empty())
        .map_or_else(|| ctx.text(&Text::NewBoard), str::to_owned)
}

/// "Garden", "Garden 2", "Garden 3"...
fn unused_name(ctx: &Context<'_>, name: &str) -> String {
    let taken = |name: &str| {
        let mut boards = ctx.state.boards.iter();
        boards.any(|(_, session)| session.board().name == name)
    };
    // A copy of "Garden 2" is "Garden 3".
    let base = name
        .rsplit_once(' ')
        .filter(|(_, end)| end.parse::<u32>().is_ok())
        .map_or(name, |(base, _)| base);
    let mut candidate = name.to_owned();
    let mut number = 2_u32;
    while taken(&candidate) {
        candidate = format!("{base} {number}");
        number += 1;
    }
    candidate
}
