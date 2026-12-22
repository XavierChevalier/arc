//! Files on their way.

use super::kit::Kit;
use super::parts::{on_approach, small_button};
use crate::Element;
use crate::view::View;
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::features::library::LibraryCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::library::{Download, DownloadStatus, human_duration, overall_progress};
use solstice_ui::controls::progress_ring;
use solstice_ui::prelude::*;

pub(super) fn view(view: &View<'_>, kit: &Kit) -> Option<Element> {
    let (colors, words) = (kit.tokens.colors, kit.words);
    let downloads = view.state.downloads.iter();
    let going: Vec<&Download> = downloads.filter(|file| file.is_unfinished()).collect();
    let (title, detail) = match going.as_slice() {
        [] => return None,
        [only] => (only.file_name.clone(), detail(view, only)),
        several => (
            words.sidebar_downloads_going(several.len()).into_owned(),
            None,
        ),
    };
    let done = overall_progress(going.iter().copied());
    let buttons = match going.as_slice() {
        [only] => buttons(kit, only),
        _ => Vec::new(),
    };
    let card = row()
        .key("downloads")
        .height(38.0)
        .shrink(0.0)
        .padding_left(10.0)
        .padding_right(8.0)
        .gap(8.0)
        .radius(12.0)
        .fill(colors.surface)
        .role(Role::Button)
        .label(title.clone())
        .description(detail.clone().unwrap_or_default())
        .tooltip(words.sidebar_downloads_open())
        .hover_group()
        .transition(motion::TOUCH)
        .glide(motion::ROWS)
        .presence(Presence::fade().collapse(), motion::ROWS)
        .when_hovered(|s| s.fill(colors.hover))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(LibraryCommand::Open(LibrarySection::Downloads).into())
        .child(progress_ring(&kit.tokens, title.clone(), done).square(18.0))
        .child(
            text(title)
                .font(12.0, 16.0)
                .truncate()
                .fill_space(),
        )
        .children(detail.map(|detail| {
            text(detail)
                .font(11.0, 14.0)
                .color(colors.text_muted)
                .single_line()
                .shrink(0.0)
        }))
        .children(buttons);
    Some(card)
}

fn detail(view: &View<'_>, file: &Download) -> Option<String> {
    if file.status == DownloadStatus::Paused {
        return Some(view.words.sidebar_download_paused().into_owned());
    }
    let left = view.state.transfers.time_left(file, view.now)?;
    let left = view.words.sidebar_download_left(&human_duration(left));
    Some(left.into_owned())
}

fn buttons(kit: &Kit, file: &Download) -> Vec<Element> {
    let words = kit.words;
    let (icon, label, command) = if file.status == DownloadStatus::Paused {
        (
            "play",
            words.sidebar_download_resume(),
            DownloadCommand::Resume(file.id),
        )
    } else {
        (
            "pause",
            words.sidebar_pause(),
            DownloadCommand::Pause(file.id),
        )
    };
    let hold = small_button(&kit.tokens, icon, label)
        .key("hold")
        .on_click(command.into());
    let cancel = small_button(&kit.tokens, "close", words.sidebar_download_cancel())
        .key("cancel")
        .on_click(DownloadCommand::Cancel(file.id).into());
    vec![on_approach(hold), on_approach(cancel)]
}
