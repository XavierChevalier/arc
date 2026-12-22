//! What becomes of a picture once it is taken.

use super::{CaptureCommand, CaptureStep, Picture, close};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::features::boards;
use crate::features::toasts::{self, Message, Offer, Problem};
use crate::ports::system::ClipboardContent;
use crate::ports::vocabulary::Text;
use crate::reply::Reply;
use solstice_domain::ids::BoardId;
use solstice_domain::library::CivilDate;
use solstice_domain::time::{DAY, HOUR, MINUTE, SECOND, Timestamp};
use std::path::PathBuf;

fn taken(ctx: &Context<'_>) -> Option<Picture> {
    match &ctx.window()?.capture()?.step {
        CaptureStep::Done(picture) => Some(picture.clone()),
        _ => None,
    }
}

pub(super) fn copy(ctx: &mut Context<'_>) {
    if let Some(picture) = taken(ctx) {
        let content = ClipboardContent::Image(picture.png.to_vec());
        ctx.system(SystemRequest::Copy(content));
        close(ctx);
        ctx.say(Message::PictureCopied);
    }
}

/// The picture stays on screen until it is on the disk: it could not be taken again.
pub(super) fn save(ctx: &mut Context<'_>, utc_offset_minutes: i32) {
    if let Some(picture) = taken(ctx) {
        let start = ctx.text(&Text::CaptureFileName);
        let date = local_date(ctx.now, utc_offset_minutes);
        let ask = ctx.ask(Purpose::PicturePlace(ctx.window));
        ctx.effect(Effect::File(FileRequest::WritePicture {
            ask,
            file_name: format!("{start} {date}.png"),
            png: picture.png,
        }));
    }
}

/// "2025-10-09 08.53.20": sorts well, and has no colon, which some systems refuse in a name.
fn local_date(now: Timestamp, utc_offset_minutes: i32) -> String {
    let CivilDate { year, month, day } = CivilDate::at(now, utc_offset_minutes);
    let time = (now.0 + i64::from(utc_offset_minutes) * MINUTE).rem_euclid(DAY);
    let (hours, minutes) = (time / HOUR, time % HOUR / MINUTE);
    let seconds = time % MINUTE / SECOND;
    format!("{year:04}-{month:02}-{day:02} {hours:02}.{minutes:02}.{seconds:02}")
}

pub(super) fn saved(ctx: &mut Context<'_>, reply: Reply) {
    match reply {
        Reply::Written(path) => {
            close(ctx);
            let offer = (Offer::Show, CaptureCommand::Reveal(path.clone()).into());
            toasts::show(ctx, Message::PictureSaved { path }, Some(offer));
        }
        Reply::Refused(reason) => ctx.say(Message::Problem(Problem::System(reason))),
        _ => {}
    }
}

pub(super) fn reveal(ctx: &mut Context<'_>, path: PathBuf) {
    ctx.system(SystemRequest::RevealFile(path));
}

pub(super) fn add_to_board(ctx: &mut Context<'_>, board: Option<BoardId>) {
    if let Some(Picture { png, source, .. }) = taken(ctx) {
        close(ctx);
        boards::add_picture(ctx, board, png, source);
    }
}
