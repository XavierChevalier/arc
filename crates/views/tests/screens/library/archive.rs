use super::*;
use solstice_domain::ids::TabId;
use solstice_domain::workspace::{ArchiveReason, Destination, Tab};

const TABS: [(&str, &str, i64, i64, ArchiveReason); 9] = [
    (
        "Night trains of Europe, timetable for the winter",
        "https://trains.example/night/winter",
        0,
        12,
        ArchiveReason::Closed,
    ),
    (
        "How lighthouses found their rhythm",
        "https://www.harbour.example/lighthouses",
        2,
        5,
        ArchiveReason::Closed,
    ),
    (
        "Weather in Brest",
        "https://weather.example/brest",
        7,
        40,
        ArchiveReason::Expired,
    ),
    (
        "A very long title about the repair of wooden boats, their hulls, their masts, their sails and the people who still know how to do it",
        "https://boats.example/repair",
        14,
        0,
        ArchiveReason::Closed,
    ),
    (
        "Rye bread, two days, no knead",
        "https://kitchen.example/bread",
        20,
        10,
        ArchiveReason::Expired,
    ),
    (
        "Orion rising over the Alps",
        "https://sky.example/orion",
        27,
        31,
        ArchiveReason::Closed,
    ),
    (
        "Invoice 2025-117",
        "https://accounts.example/invoices/117",
        51,
        2,
        ArchiveReason::Cleared,
    ),
    (
        "",
        "https://notes.example/untitled",
        53,
        0,
        ArchiveReason::Expired,
    ),
    (
        "Solstices et équinoxes : pourquoi les jours raccourcissent",
        "https://astronomie.example/solstices",
        75,
        20,
        ArchiveReason::Closed,
    ),
];

pub(super) fn fill(browser: &mut Browser) {
    let space = browser.window().space;
    browser.arrange(|state| {
        for (rank, (title, url, hours, minutes, reason)) in TABS.iter().enumerate().rev() {
            let id = TabId(5_000 + rank as u64);
            let at = ago(*hours, *minutes);
            let mut tab = Tab::new(id, *url, at);
            tab.title = (*title).into();
            let today = Destination::Today { space, index: 0 };
            state.workspace.insert_tab(tab, today).unwrap();
            state.workspace.archive_item(id, *reason, at).unwrap();
        }
    });
}
