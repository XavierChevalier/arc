//! Pictures: files, captures, and the images nobody uses any more.

use super::session::BoardSession;
use super::{BoardCommand, Tool, canvas_size, save_if_needed, shelf};
use crate::asks::{AskId, Purpose};
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::features::toasts::{self, Message, Offer, Problem};
use crate::ports::system::{FileDialog, FileDialogKind, FileFilter};
use crate::ports::vocabulary::Text;
use crate::reply::Reply;
use solstice_domain::canvas::{Edit, Shape, ShapeKind};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Where an image comes from and where it goes, remembered while it is read and stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImageOrigin {
    /// The address of the page it shows.
    source: Option<String>,
    spot: Spot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Spot {
    /// The middle of what is on screen.
    InSight,
    /// Centred on a point of the board, in whole units.
    At { x: i32, y: i32 },
    /// Next to what the board already holds: the user is not looking at it.
    BesideContent,
}

const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
/// Larger files are not worth the memory.
const LARGEST_FILE: usize = 64 * 1024 * 1024;
/// The longest side of an image when it arrives.
const LONGEST_SIDE: f32 = 640.0;
/// The share of the view it may take.
const SHARE: f32 = 0.7;
const AIR: f32 = 32.0;
/// Files dropped together are laid like cards.
const CARD_STEP: i32 = 28;

pub(super) fn choose(ctx: &mut Context<'_>, board: BoardId) {
    if ctx.state.boards.get(board).is_none() {
        return;
    }
    let dialog = FileDialog {
        kind: FileDialogKind::OpenFiles,
        title: ctx.text(&Text::ChoosePictures),
        directory: None,
        filters: vec![FileFilter {
            name: ctx.text(&Text::PictureFiles),
            extensions: EXTENSIONS.map(str::to_owned).into(),
        }],
    };
    let ask = ask(ctx, board, None, Spot::InSight);
    ctx.system(SystemRequest::ShowDialog { ask, dialog });
}

pub(super) fn drop(ctx: &mut Context<'_>, board: BoardId, paths: Vec<PathBuf>, position: Point) {
    let Some(session) = ctx.state.boards.get(board) else {
        return;
    };
    let at = session.viewport.to_board(position);
    let origin = ImageOrigin {
        source: None,
        spot: Spot::At {
            x: at.x.round() as i32,
            y: at.y.round() as i32,
        },
    };
    read(ctx, board, &origin, paths);
}

pub(super) fn paste(ctx: &mut Context<'_>, board: BoardId) {
    if ctx.state.boards.get(board).is_some() {
        let ask = ask(ctx, board, None, Spot::InSight);
        ctx.system(SystemRequest::PasteImage { ask });
    }
}

/// Keeps a picture and puts it on a board, a new one if none is given.
pub(crate) fn add_picture(
    ctx: &mut Context<'_>,
    board: Option<BoardId>,
    png: Arc<[u8]>,
    source: String,
) {
    let known = board.filter(|board| ctx.state.boards.get(*board).is_some());
    let board = known.unwrap_or_else(|| shelf::create(ctx));
    let ask = ask(ctx, board, Some(source), Spot::BesideContent);
    ctx.effect(Effect::File(FileRequest::StoreAsset { ask, bytes: png }));
}

fn ask(ctx: &mut Context<'_>, board: BoardId, source: Option<String>, spot: Spot) -> AskId {
    let origin = ImageOrigin { source, spot };
    ctx.ask(Purpose::BoardImage { board, origin })
}

/// Follows an image: chosen, read, stored, placed.
pub(crate) fn on_reply(ctx: &mut Context<'_>, board: BoardId, origin: ImageOrigin, reply: Reply) {
    match reply {
        Reply::Files(paths) => read(ctx, board, &origin, paths),
        Reply::Read(bytes) => {
            let ask = ctx.ask(Purpose::BoardImage { board, origin });
            let bytes = bytes.into();
            ctx.effect(Effect::File(FileRequest::StoreAsset { ask, bytes }));
        }
        Reply::Asset { name, size } => place(ctx, board, origin, name, size),
        Reply::NoPicture => {
            let ask = ctx.ask(Purpose::BoardImage { board, origin });
            ctx.system(SystemRequest::Paste { ask });
        }
        Reply::Pasted(text) => paste_text(ctx, board, &text.unwrap_or_default()),
        Reply::Refused(_) => ctx.say(Message::Problem(Problem::ImageUnreadable)),
        _ => {}
    }
}

fn paste_text(ctx: &mut Context<'_>, board: BoardId, text: &str) {
    let (now, view, text) = (ctx.now, canvas_size(ctx, board), text.trim());
    if text.is_empty() {
        ctx.say(Message::Problem(Problem::ClipboardEmpty));
        return;
    }
    if let Some(session) = ctx.state.boards.get_mut_unsaved(board) {
        session.paste_text(text, view, now);
        save_if_needed(ctx, board);
    }
}

fn read(ctx: &mut Context<'_>, board: BoardId, origin: &ImageOrigin, paths: Vec<PathBuf>) {
    for (path, index) in paths.into_iter().zip(0..) {
        let mut origin = origin.clone();
        if let Spot::At { x, y } = &mut origin.spot {
            *x = x.saturating_add(index * CARD_STEP);
            *y = y.saturating_add(index * CARD_STEP);
        }
        let ask = ctx.ask(Purpose::BoardImage { board, origin });
        ctx.effect(Effect::File(FileRequest::Read {
            ask,
            path,
            limit: LARGEST_FILE,
        }));
    }
}

fn place(ctx: &mut Context<'_>, board: BoardId, origin: ImageOrigin, asset: String, size: Size) {
    let (now, view) = (ctx.now, canvas_size(ctx, board));
    let Some(session) = ctx.state.boards.get_mut_unsaved(board) else {
        return;
    };
    let from_elsewhere = origin.spot == Spot::BesideContent;
    let shape = Shape {
        id: 0,
        bounds: session.room_for(size, &origin.spot, view),
        kind: ShapeKind::Image {
            asset,
            source_url: origin.source,
        },
        color: brand::INK,
        stroke_width: 0.0,
    };
    session.stop_writing(now);
    session.release(now);
    let added = session.apply(Edit::Add(vec![shape]), now);
    session.selection = added.into_iter().collect();
    session.tool = Tool::Select;
    save_if_needed(ctx, board);
    if from_elsewhere {
        let message = Message::PictureAdded {
            board: shelf::shown_name(ctx, board),
        };
        let offer = (Offer::Show, BoardCommand::Open(board).into());
        toasts::show(ctx, message, Some(offer));
    }
}

/// Deletes the images that no board shows, nor could show again by going back.
pub(crate) fn clean_images(ctx: &mut Context<'_>) {
    let used: BTreeSet<String> = ctx
        .state
        .boards
        .iter()
        .flat_map(|(_, session)| session.editor.assets())
        .map(str::to_owned)
        .collect();
    ctx.effect(Effect::File(FileRequest::KeepAssets(used)));
}

impl BoardSession {
    fn room_for(&self, size: Size, spot: &Spot, view: Size) -> Rect {
        let seen = self.viewport.visible(view);
        let in_view = matches!(spot, Spot::InSight | Spot::At { .. }) && view.width > 0.0;
        let most = if in_view {
            Size::new(seen.width * SHARE, seen.height * SHARE)
        } else {
            Size::new(LONGEST_SIDE, LONGEST_SIDE)
        };
        let scale = (most.width.min(LONGEST_SIDE) / size.width.max(1.0))
            .min(most.height.min(LONGEST_SIDE) / size.height.max(1.0))
            .min(1.0);
        let (width, height) = (size.width.max(1.0) * scale, size.height.max(1.0) * scale);
        let centered =
            |at: Point| Rect::new(at.x - width / 2.0, at.y - height / 2.0, width, height);
        match spot {
            Spot::InSight => self.free_spot(centered(seen.center())),
            Spot::At { x, y } => centered(Point::new(*x as f32, *y as f32)),
            Spot::BesideContent => self.board().content().map_or_else(
                || centered(Point::default()),
                |content| Rect::new(content.right() + AIR, content.y, width, height),
            ),
        }
    }

    /// Steps aside from an image already exactly there.
    pub(super) fn free_spot(&self, mut frame: Rect) -> Rect {
        let step = Point::new(CARD_STEP as f32, CARD_STEP as f32);
        let taken = |frame: &Rect| {
            let mut shapes = self.board().shapes.iter();
            shapes.any(|shape| {
                (shape.bounds.x - frame.x).abs() < 1.0 && (shape.bounds.y - frame.y).abs() < 1.0
            })
        };
        while taken(&frame) {
            frame = frame.translated(step);
        }
        frame
    }
}
