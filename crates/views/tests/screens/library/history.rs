use super::*;
use solstice_domain::library::HistoryEntry;

const VISITS: [(&str, &str, i64, i64); 12] = [
    (
        "Night trains of Europe, timetable for the winter",
        "https://trains.example/night/winter",
        0,
        2,
    ),
    (
        "Search: night train brest vienna",
        "https://search.example/?q=night+train",
        0,
        4,
    ),
    (
        "How lighthouses found their rhythm",
        "https://www.harbour.example/lighthouses",
        1,
        5,
    ),
    (
        "A very long title about the repair of wooden boats, their hulls, their masts, their sails and the people who still know how to do it",
        "https://boats.example/repair",
        3,
        0,
    ),
    ("Weather in Brest", "https://weather.example/brest", 7, 40),
    (
        "Rye bread, two days, no knead",
        "https://kitchen.example/bread",
        14,
        10,
    ),
    (
        "Orion rising over the Alps",
        "https://sky.example/orion",
        15,
        31,
    ),
    ("", "https://notes.example/untitled/page", 16, 0),
    (
        "Solstices et équinoxes : pourquoi les jours raccourcissent",
        "https://astronomie.example/solstices",
        20,
        20,
    ),
    ("Tide tables", "https://harbour.example/tides", 42, 20),
    (
        "Maps of the coast, 1693",
        "https://archive.example/maps/1693",
        43,
        20,
    ),
    ("Rust, the book", "https://doc.example/book", 44, 20),
];

pub(super) fn fill(browser: &mut Browser) {
    browser.arrange(|state| {
        let profile = state.workspace.profiles()[0].id;
        let entries = VISITS.iter().enumerate();
        let entries = entries.map(|(rank, (title, url, hours, minutes))| HistoryEntry {
            id: 100 - i64::try_from(rank).unwrap(),
            url: (*url).into(),
            title: (*title).into(),
            favicon: None,
            profile,
            visited_at: ago(*hours, *minutes),
            visit_count: 1,
        });
        state.library.history.entries = entries.collect();
        state.library.history.profile = Some(profile);
    });
}
