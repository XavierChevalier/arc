//! The files that came from the web, and those on their way.

use super::days::{by_day, list, time_of_day};
use super::kind::Kind;
use super::parts;
use crate::Element;
use crate::view::View;
use crate::words::Words;
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::state::WindowKind;
use solstice_domain::ids::DownloadId;
use solstice_domain::library::{Download, DownloadStatus, human_duration, human_size, human_speed};
use solstice_ui::controls::{ButtonLook, Tokens, button, icon_button, progress_bar};
use solstice_ui::prelude::*;

const DONE_HEIGHT: f32 = 58.0;
const RUNNING_HEIGHT: f32 = 70.0;

/// What a row needs once the view is gone.
struct Row {
    id: DownloadId,
    name: String,
    kind: Kind,
    status: DownloadStatus,
    /// Size, speed, time left, site: what makes sense at this point.
    details: String,
    time: String,
    /// `None` when the server did not announce a size.
    progress: Option<f32>,
    dangerous: bool,
}

impl Row {
    const fn is_unfinished(&self) -> bool {
        matches!(
            self.status,
            DownloadStatus::InProgress | DownloadStatus::Paused
        )
    }
}

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    // The files of private windows are nobody else's business.
    let is_private = view.window.kind == WindowKind::Private;
    let transfers = &view.state.transfers;
    let mut downloads: Vec<&Download> = view
        .state
        .downloads
        .iter()
        .filter(|download| transfers.is_private(download.id) == is_private)
        .collect();
    if downloads.is_empty() {
        let nothing = parts::empty_page(
            view,
            "download",
            words.no_downloads(),
            words.downloads_explained(),
        );
        return parts::page(view, words.library_downloads(), Vec::new(), nothing);
    }
    downloads.sort_by_key(|download| std::cmp::Reverse((download.started_at, download.id)));
    let can_clear = downloads.iter().any(|download| !download.is_unfinished());
    let described = downloads
        .into_iter()
        .map(|download| (download.started_at, describe(view, download)));
    let (tokens, words) = (*view.tokens(), view.words);
    let height = |row: &Row| {
        if row.is_unfinished() {
            RUNNING_HEIGHT
        } else {
            DONE_HEIGHT
        }
    };
    let content = list(
        view,
        by_day(view, described),
        height,
        move |row| item(&tokens, words, row),
        row,
    );
    let clear = button(&tokens, ButtonLook::Quiet, words.clear_downloads())
        .key("clear-downloads")
        .disabled(!can_clear)
        .on_click(DownloadCommand::ClearFinished.into());
    parts::page(view, words.library_downloads(), vec![clear], content)
}

fn describe(view: &View<'_>, download: &Download) -> Row {
    Row {
        id: download.id,
        name: download.file_name.clone(),
        kind: Kind::of(&download.file_name, &download.mime_type),
        status: download.status,
        details: details(view, download),
        time: time_of_day(view, download.started_at),
        progress: download.progress(),
        dangerous: download.dangerous,
    }
}

fn details(view: &View<'_>, download: &Download) -> String {
    let words = view.words;
    let size = |bytes| human_size(bytes, words.units());
    let received = size(download.received_bytes);
    let amount = download.total_bytes.map_or_else(
        || received.clone(),
        |total| words.downloaded_of(&received, &size(total)).into_owned(),
    );
    let site = parts::site_name(&download.url);
    let transfers = &view.state.transfers;
    let parts = match download.status {
        DownloadStatus::InProgress => {
            let speed = transfers.speed(download.id, view.now);
            let left = transfers.time_left(download, view.now);
            vec![
                Some(amount),
                speed.map(|speed| human_speed(speed, words.units())),
                left.map(|left| words.download_time_left(&human_duration(left)).into_owned()),
            ]
        }
        DownloadStatus::Paused => vec![Some(words.download_paused().into_owned()), Some(amount)],
        DownloadStatus::Completed => vec![Some(received), Some(site)],
        DownloadStatus::Cancelled => {
            vec![Some(words.download_cancelled().into_owned()), Some(site)]
        }
        DownloadStatus::Interrupted => {
            vec![Some(words.download_interrupted().into_owned()), Some(site)]
        }
    };
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn item(tokens: &Tokens, words: Words, file: &Row) -> Element {
    let colors = tokens.colors;
    let is_lost = matches!(
        file.status,
        DownloadStatus::Cancelled | DownloadStatus::Interrupted
    );
    let name = parts::body(tokens, file.name.clone())
        .weight(500)
        .truncate_middle()
        .when(is_lost, |name| name.color(colors.text_muted));
    let warning = file.dangerous.then(|| {
        icon("warning")
            .square(15.0)
            .color(colors.warning)
            .label(words.can_run_code())
            .tooltip(words.can_run_code())
    });
    let details = parts::detail(tokens, file.details.clone())
        .truncate()
        .when(file.status == DownloadStatus::Interrupted, |details| {
            details.color(colors.danger)
        });
    let about = column()
        .gap(1.0)
        .fill_space()
        .child(row().gap(6.0).child(name).children(warning))
        .child(details)
        .children(file.is_unfinished().then(|| progress(tokens, words, file)));
    let main = row()
        .key("file")
        .full_height()
        .fill_space()
        .gap(12.0)
        .padding_x(10.0)
        .radius(11.0)
        .child(tile(tokens, file.kind, is_lost))
        .child(about);
    let main = if file.status == DownloadStatus::Completed {
        let open = main
            .role(Role::Button)
            .label(words.open_downloaded(&file.name))
            .description(file.details.clone())
            .cursor(Cursor::Pointer)
            .on_click(DownloadCommand::Open(file.id).into());
        parts::focus_ring(tokens, open)
    } else {
        main
    };
    let time = parts::detail(tokens, file.time.clone())
        .shrink(0.0)
        .margin_right(6.0);
    row()
        .key(("download", file.id.0))
        .role(Role::ListItem)
        .label(file.name.clone())
        .description(file.details.clone())
        .hover_group()
        .full_height()
        .gap(2.0)
        .padding_right(8.0)
        .radius(11.0)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .glide(motion::ROWS)
        .child(main)
        .child(time)
        .children(controls(tokens, words, file))
}

fn tile(tokens: &Tokens, kind: Kind, is_lost: bool) -> Element {
    let color = if is_lost {
        tokens.colors.text_muted
    } else {
        kind.color(&tokens.colors)
    };
    row()
        .square(38.0)
        .shrink(0.0)
        .centered()
        .radius(10.0)
        .fill(color.alpha(0.13))
        .child(icon(kind.icon()).square(20.0).color(color))
        .decorative()
}

fn progress(tokens: &Tokens, words: Words, file: &Row) -> Element {
    let is_paused = file.status == DownloadStatus::Paused;
    // Without a size the bar runs from side to side, unless nothing moves.
    let done = file.progress.or(is_paused.then_some(0.0));
    progress_bar(tokens, words.progress_of(&file.name), done)
        .key("progress")
        .margin_top(6.0)
        .opacity(if is_paused { 0.5 } else { 1.0 })
        .transition(motion::TOUCH)
}

/// What can be done with a file, given where it is.
fn controls(tokens: &Tokens, words: Words, file: &Row) -> Vec<Element> {
    let id = file.id;
    let control = |icon, label, command: DownloadCommand| {
        icon_button(tokens, icon, label)
            .key(icon)
            .on_click(command.into())
    };
    let remove = || {
        let label = words.remove_download();
        parts::on_demand(tokens, control("close", label, DownloadCommand::Remove(id)))
    };
    let cancel = || {
        control(
            "close",
            words.cancel_download(),
            DownloadCommand::Cancel(id),
        )
    };
    let again = || control("reload", words.retry_download(), DownloadCommand::Retry(id));
    match file.status {
        DownloadStatus::InProgress => vec![
            control("pause", words.pause_download(), DownloadCommand::Pause(id)),
            cancel(),
        ],
        DownloadStatus::Paused => vec![
            control("play", words.resume_download(), DownloadCommand::Resume(id)),
            cancel(),
        ],
        DownloadStatus::Completed => vec![
            control(
                "folder-open",
                words.reveal_file(),
                DownloadCommand::Reveal(id),
            ),
            remove(),
        ],
        DownloadStatus::Cancelled | DownloadStatus::Interrupted => vec![again(), remove()],
    }
}
