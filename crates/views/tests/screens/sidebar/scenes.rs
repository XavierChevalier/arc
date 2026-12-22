//! Sidebars worth a picture.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::furnished::{Home, wake};
use solstice_application::features::folders::FeedStatus;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::DownloadId;
use solstice_domain::library::{Download, DownloadStatus};
use solstice_domain::page::{MediaState, PageError};
use solstice_domain::settings::LanguagePreference;
use solstice_domain::workspace::{Destination, FeedSource};
use solstice_testkit::browser::{Browser, START};

/// A bit of everything.
pub(crate) fn lived_in(preset: &str) -> Browser {
    let mut home = Home::new();
    let space = home.space();
    home.theme(space, preset);
    home.add_space("Atelier", "flask", "after-rain");
    home.add_space("Voyages", "plane", "clear-noon");
    home.add_space("Lecture", "book", "slow-dusk");
    let mail = home.favorite("https://mail.example.com/", "Mail");
    let agenda = home.favorite("https://agenda.example.org/", "Agenda");
    home.favorite("https://music.example.net/", "Radio");
    home.favorite("https://photos.example.net/", "Photos");
    home.favorite("https://kanban.example.net/", "Kanban");
    let docs = home.pinned("https://docs.example.org/guide", "Handbook");
    let folder = home.folder("House hunting");
    let flat = home.filed(
        folder,
        "https://flats.example.com/12",
        "Two rooms near the canal",
    );
    home.filed(folder, "https://bank.example.com/loans", "Loan simulator");
    let closed = home.folder("Recipes");
    home.filed(closed, "https://food.example.com/soup", "Soup");
    let news = home.today("https://news.example.com/", "The morning edition");
    let long = home.today(
        "https://journal.example.edu/articles/1865",
        "On the slow migration of glaciers and what their retreat leaves behind",
    );
    let left = home.today("https://map.example.com/", "Map");
    let right = home.today("https://trains.example.com/", "Timetable");
    home.split(left, right);
    let talk = home.today("https://talks.example.com/", "A talk about bridges");
    home.today("https://weather.example.com/", "Weather");
    home.workspace.set_collapsed(closed, true).unwrap();
    let mut browser = home.browser();
    wake(
        &mut browser,
        &[mail, agenda, docs, flat, news, left, right],
        |_| {},
    );
    wake(&mut browser, &[talk], |page| {
        page.audible = true;
        page.media = Some(MediaState {
            playing: true,
            title: "Bridges that move".to_owned(),
            artist: "The long span".to_owned(),
            has_video: true,
            aspect_ratio: None,
        });
    });
    wake(&mut browser, &[flat], |page| page.crashed = true);
    browser.send(TabCommand::Activate(long.into()));
    wake(&mut browser, &[long], |page| {
        page.can_go_back = true;
    });
    browser
}

/// A favourite in each state: on screen, playing, muted, elsewhere than its home, crashed, asleep.
pub(crate) fn pebbles(preset: &str) -> Browser {
    let mut home = Home::new();
    let space = home.space();
    home.theme(space, preset);
    let tabs = ["mail", "radio", "talks", "docs", "map", "photos"]
        .map(|name| home.favorite(&format!("https://{name}.example.com/"), name));
    let [mail, radio, talks, docs, map, _asleep] = tabs;
    let elsewhere = "https://docs.example.com/deep/page";
    home.workspace.set_url(docs, elsewhere).unwrap();
    let mut browser = home.browser();
    browser.send(TabCommand::Activate(mail.into()));
    wake(&mut browser, &[mail, docs], |_| {});
    wake(&mut browser, &[radio], |page| page.audible = true);
    wake(&mut browser, &[talks], |page| page.muted = true);
    wake(&mut browser, &[map], |page| page.crashed = true);
    browser
}

/// Things in the middle of happening: a page that arrives, one that cannot, a feed that is being
/// read, a file on its way, and the pointer nowhere.
pub(crate) fn busy(preset: &str) -> Browser {
    let mut home = Home::new();
    let space = home.space();
    home.theme(space, preset);
    let away = home.pinned("https://docs.example.org/guide", "Handbook");
    let folder = home.folder("A rather long name for a folder of recipes");
    let feed = FeedSource {
        url: "https://food.example.com/feed".to_owned(),
        refresh_minutes: 60,
    };
    home.workspace.set_feed(folder, Some(feed)).unwrap();
    home.filed(
        folder,
        "https://food.example.com/bread",
        "Bread without kneading",
    );
    let news = home.today("https://news.example.com/", "The morning edition");
    let failed = home.today("https://broken.example.com/", "Nothing answers here");
    let muted = home.today("https://talks.example.com/", "A talk about bridges");
    let elsewhere = "https://docs.example.org/deep/page";
    home.workspace.set_url(away, elsewhere).unwrap();
    let mut browser = home.browser();
    browser.send(TabCommand::Activate(news.into()));
    wake(&mut browser, &[failed, muted, away], |_| {});
    wake(&mut browser, &[news], |page| {
        page.loading = true;
        page.progress = 0.4;
    });
    wake(&mut browser, &[failed], |page| {
        page.error = Some(PageError {
            code: -105,
            name: "ERR_NAME_NOT_RESOLVED".to_owned(),
            url: page.url.clone(),
        });
    });
    wake(&mut browser, &[muted], |page| page.muted = true);
    browser.arrange(|state| {
        let status = FeedStatus {
            refreshing: true,
            ..FeedStatus::default()
        };
        state.settings.reduce_motion = true;
        state.feeds.insert(folder, status);
        state
            .downloads
            .push(download(1, "Rapport annuel 2025.pdf", 0.62));
    });
    browser
}

pub(crate) fn download(id: u64, name: &str, done: f64) -> Download {
    const SIZE: u64 = 48_000_000;
    Download {
        id: DownloadId(id),
        url: format!("https://files.example.com/{id}"),
        file_name: name.to_owned(),
        path: name.into(),
        mime_type: "application/octet-stream".to_owned(),
        received_bytes: (SIZE as f64 * done) as u64,
        total_bytes: Some(SIZE),
        status: DownloadStatus::InProgress,
        started_at: START,
        ended_at: None,
        dangerous: false,
    }
}

/// Nothing but a space.
pub(crate) fn empty(preset: &str) -> Browser {
    let mut home = Home::new();
    let space = home.space();
    home.theme(space, preset);
    home.browser()
}

pub(crate) fn in_french(mut browser: Browser) -> Browser {
    browser.arrange(|state| state.settings.language = LanguagePreference::French);
    browser
}

/// Several spaces, some of which share the cookies of another profile.
pub(crate) fn worlds(count: usize) -> Browser {
    let icons = [
        "flask", "plane", "book", "code", "leaf", "music", "bell", "flag", "key",
    ];
    let mut home = Home::new();
    let first = home.space();
    home.theme(first, "clear-noon");
    let others = icons.iter().cycle().take(count - 1).enumerate();
    let others: Vec<_> = others
        .map(|(index, icon)| home.add_space(&format!("Space {}", index + 2), icon, "slow-dusk"))
        .collect();
    home.add_profile("Work", &others[..others.len() / 2]);
    home.pinned("https://docs.example.org/", "Handbook");
    let news = home.today("https://news.example.com/", "The morning edition");
    let elsewhere = Destination::Today {
        space: others[0],
        index: 0,
    };
    home.tab(elsewhere, "https://lab.example.com/", "Measures");
    let mut browser = home.browser();
    browser.send(TabCommand::Activate(news.into()));
    browser
}
