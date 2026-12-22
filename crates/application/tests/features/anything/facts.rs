//! What pages, the system and time do.

use super::Deed;
use super::deeds::DISPOSITIONS;
use super::world::{Pick, SECRET, World};
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::ports::engine::{ContextTarget, EngineEvent, Secret, TransferState};
use solstice_application::ports::system::{Fetched, SystemEvent};
use solstice_application::state::LivePage;
use solstice_domain::ids::TabId;
use solstice_domain::page::MediaState;
use solstice_domain::permissions::PermissionKind;
use solstice_domain::time::{DAY, HOUR, MINUTE};

macro_rules! facts {
    ($($name:literal => |$world:ident, $pick:ident| $act:expr;)+) => {
        pub(super) const ALL: &[Deed] = &[$(Deed { name: $name, run: |$world, $pick| $act }),+];
    };
}

facts! {
    "a page arrives" => |w, p| {
        let tab = w.page(p);
        let (url, title) = (w.address_from(tab, p.other()), title(w, tab));
        w.browser.load(tab, &url, title);
    };
    "a page changes its icon" => |w, p| {
        let tab = w.page(p);
        let url = Some(format!("{}icon.png", w.address_from(tab, p.other())));
        w.report(EngineEvent::FaviconChanged { tab, url });
    };
    "a page fails" => |w, p| {
        let tab = w.page(p);
        let (code, name) = (-105, "ERR_NAME_NOT_RESOLVED".into());
        let url = w.address_from(tab, p.other());
        w.report(EngineEvent::LoadFailed { tab, code, name, url });
    };
    "a page falls" => |w, p| w.report(EngineEvent::Crashed { tab: w.page(p) });
    "a page opens another" => |w, p| {
        let opener = w.page(p);
        w.report(EngineEvent::OpenRequested {
            opener,
            url: w.address_from(opener, p.other()),
            disposition: DISPOSITIONS[p.1 % DISPOSITIONS.len()],
            user_gesture: true,
        });
    };
    "a page closes itself" => |w, p| w.report(EngineEvent::ClosedByPage { tab: w.page(p) });
    "a page has something to lose" => |w, p| w.browser.leave_unsaved(w.page(p));
    "a film plays" => |w, p| media(w, w.page(p), Some(true));
    "a film pauses" => |w, p| media(w, w.page(p), Some(false));
    "a film ends" => |w, p| media(w, w.page(p), None);
    "a page is heard" => |w, p| {
        w.report(EngineEvent::AudibleChanged { tab: w.page(p), audible: p.1 % 2 == 0 });
    };
    "a page covers the window" => |w, p| {
        w.report(EngineEvent::FullscreenChanged { tab: w.page(p), fullscreen: p.1 % 3 > 0 });
    };
    "the wheel zooms a page" => |w, p| {
        w.report(EngineEvent::ZoomChanged { tab: w.page(p), factor: 0.5 + p.1 as f64 / 4.0 });
    };
    "a menu opens on a page" => |w, p| {
        let tab = w.page(p);
        let link = Some(w.address_from(tab, p.other()));
        let target = ContextTarget { link, ..ContextTarget::default() };
        w.report(EngineEvent::ContextMenu { tab, target });
    };
    "a page asks for the camera" => |w, p| {
        let (tab, request) = (w.page(p), w.question());
        w.report(EngineEvent::PermissionAsked {
            request,
            tab,
            origin: w.address_from(tab, p.other()),
            permissions: vec![PermissionKind::Camera],
            user_gesture: true,
        });
    };
    "a page receives a password" => |w, p| {
        let tab = w.page(p);
        w.report(EngineEvent::LoginSubmitted {
            tab,
            origin: w.address_from(tab, p.other()),
            username: "ada".into(),
            password: Secret::new("lovelace"),
        });
    };
    "a page offers a file" => |w, p| {
        let (tab, download) = (w.page(p), w.download());
        w.report(EngineEvent::DownloadOffered {
            download,
            tab,
            url: w.address_from(tab, p.other()),
            file_name: format!("{}.txt", title(w, tab)),
            mime_type: "text/plain".into(),
            total_bytes: Some(1_000),
        });
    };
    "a directory is read" => |w, _p| for ask in std::mem::take(&mut w.directories) {
        let names = Vec::new();
        w.browser.storage(StorageEvent::DirectoryListed { ask, names });
    };
    "a file arrives" => |w, p| {
        let state = if p.1 % 2 == 0 { TransferState::Running } else { TransferState::Completed };
        if let Some(download) = p.one_of(&w.downloads()) {
            let (received_bytes, total_bytes) = (500, Some(1_000));
            w.report(EngineEvent::DownloadProgress { download, received_bytes, total_bytes, state });
        }
    };
    "a download is removed" => |w, p| w.on_download(p, DownloadCommand::Remove);
    "a window comes to the front" => |w, p| w.window_event(p, WindowEvent::Focused(true));
    "a page is clicked" => |w, p| {
        let tab = Some(w.tab(p.other()));
        w.window_event(p, WindowEvent::PageFocused(tab));
    };
    "the system closes a window" => |w, p| w.window_event(p, WindowEvent::CloseRequested);
    "another application opens a link" => |w, p| {
        let link = format!("https://site{}.example/link", p.0 % 4);
        w.browser.system(SystemEvent::AddressesReceived(vec![link]));
    };
    "feeds are read" => |w, p| read_feeds(w, p);
    "a minute passes" => |w, _p| w.browser.advance(MINUTE);
    "an hour passes" => |w, _p| w.browser.advance(HOUR);
    "a day passes" => |w, _p| w.browser.advance(DAY);
}

fn title(world: &World, tab: TabId) -> &'static str {
    let page = world.state().page(tab);
    if page.is_some_and(LivePage::is_private) {
        SECRET
    } else {
        "Title"
    }
}

fn media(world: &mut World, tab: TabId, playing: Option<bool>) {
    let media = playing.map(|playing| MediaState {
        playing,
        title: title(world, tab).into(),
        artist: String::new(),
        has_video: true,
        aspect_ratio: Some(16.0 / 9.0),
    });
    world.report(EngineEvent::MediaChanged { tab, media });
}

/// Answers the feeds asked for since the last effects were looked at.
fn read_feeds(world: &mut World, pick: Pick) {
    for (ask, url) in std::mem::take(&mut world.feeds) {
        let entry = |index: usize| {
            format!("<item><title>{index}</title><link>https://news.example/{index}</link></item>")
        };
        let entries: String = (0..pick.0 % 4)
            .map(|index| entry(index + pick.1 % 3))
            .collect();
        let feed =
            format!("<rss version=\"2.0\"><channel><title>News</title>{entries}</channel></rss>");
        let result = Ok(Fetched {
            url,
            mime_type: "application/rss+xml".into(),
            bytes: feed.into_bytes(),
        });
        world.browser.system(SystemEvent::Fetched { ask, result });
    }
}
