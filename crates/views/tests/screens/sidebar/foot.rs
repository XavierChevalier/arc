//! What goes on while the user looks elsewhere: what plays, and files on their way.

use super::furnished::{Known, known, row, wake};
use super::scenes::download;
use crate::support::screen;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::{Download, DownloadStatus};
use solstice_domain::page::MediaState;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, button, role};

fn playing(browser: &mut Browser, tab: TabId, playing: bool, has_video: bool) {
    wake(browser, &[tab], |page| {
        page.audible = playing;
        page.media = Some(MediaState {
            playing,
            title: "Bridges that move".to_owned(),
            artist: String::new(),
            has_video,
            aspect_ratio: None,
        });
    });
}

fn now_playing() -> Query {
    role(Role::Group).named("Now playing")
}

#[test]
fn what_plays_elsewhere_can_be_paused_and_muted_from_here() {
    let Known {
        mut browser, news, ..
    } = known();
    playing(&mut browser, news, true, false);
    let mut screen = screen(browser);
    screen.click(button("Pause").within(now_playing()));
    screen.click(button("Mute").within(now_playing()));
    assert_eq!(
        screen.messages(),
        [
            Command::Page(news, PageCommand::TogglePlayback),
            Command::Page(news, PageCommand::ToggleMute)
        ]
    );
    assert!(!screen.exists(button("Show in a corner")), "no picture");
}

#[test]
fn a_video_can_be_brought_back_to_a_corner() {
    let Known {
        mut browser, news, ..
    } = known();
    playing(&mut browser, news, false, true);
    let mut screen = screen(browser);
    assert!(screen.exists(button("Play").within(now_playing())));
    screen.click(button("Show in a corner").within(now_playing()));
    assert_eq!(screen.messages(), [MiniPlayerCommand::Show(news).into()]);
}

#[test]
fn the_name_of_what_plays_leads_to_its_tab() {
    let Known {
        mut browser, news, ..
    } = known();
    playing(&mut browser, news, true, false);
    let mut screen = screen(browser);
    screen.click(button("Go to Bridges that move"));
    assert_eq!(
        screen.messages(),
        [TabCommand::Activate(news.into()).into()]
    );
    screen.settle();
    // It is on screen now: nothing left to say about it.
    assert!(screen.find(row("News")).selected);
    assert!(!screen.exists(now_playing()));
}

fn with_downloads(files: Vec<Download>) -> Browser {
    let mut browser = known().browser;
    browser.arrange(|state| state.downloads.extend(files));
    browser
}

#[test]
fn a_file_on_its_way_shows_how_far_it_is() {
    let screen = screen(with_downloads(vec![download(1, "Report.pdf", 0.25)]));
    let ring = screen.find(role(Role::ProgressIndicator).named("Report.pdf"));
    assert!((ring.amount.unwrap() - 0.25).abs() < 0.01);
}

#[test]
fn a_download_can_be_held_resumed_and_given_up() {
    let file = button("Report.pdf");
    let mut going = screen(with_downloads(vec![download(1, "Report.pdf", 0.25)]));
    going.hover(&file);
    going.settle();
    going.click(button("Pause").within(&file));
    going.click(button("Cancel the download").within(&file));
    let id = DownloadId(1);
    let expected = [DownloadCommand::Pause(id), DownloadCommand::Cancel(id)];
    assert_eq!(going.messages(), expected.map(Command::from));

    let held = Download {
        status: DownloadStatus::Paused,
        ..download(1, "Report.pdf", 0.25)
    };
    let mut held = screen(with_downloads(vec![held]));
    assert_eq!(held.find(&file).description.as_deref(), Some("Paused"));
    held.hover(&file);
    held.settle();
    held.click(button("Resume").within(&file));
    assert_eq!(held.messages(), [DownloadCommand::Resume(id).into()]);
}

#[test]
fn several_downloads_are_counted_and_lead_to_the_library() {
    let files = vec![download(1, "Report.pdf", 0.2), download(2, "Song.ogg", 0.6)];
    let mut screen = screen(with_downloads(files));
    screen.click(button("2 downloads"));
    let open = LibraryCommand::Open(LibrarySection::Downloads);
    assert_eq!(screen.messages(), [open.into()]);
}

#[test]
fn nothing_is_said_once_the_files_have_arrived() {
    let done = Download {
        status: DownloadStatus::Completed,
        ..download(1, "Report.pdf", 1.0)
    };
    let screen = screen(with_downloads(vec![done]));
    assert!(!screen.exists(role(Role::ProgressIndicator).within(role(Role::Navigation))));
}
