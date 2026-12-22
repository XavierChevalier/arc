use super::*;

#[test]
fn a_visit_is_listed_with_its_details() {
    let mut history = history();
    visit(&mut history, "https://example.com/", "Example", NOW);
    let entries = search(&history, "");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Example");
    assert_eq!(entries[0].visited_at, NOW);
    assert_eq!(entries[0].visit_count, 1);
    assert_eq!(entries[0].profile, ADA);
}

#[test]
fn the_last_visited_page_comes_first() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "", NOW);
    visit(&mut history, "https://b.test/", "", NOW.plus(HOUR));
    visit(&mut history, "https://a.test/", "", NOW.plus(2 * HOUR));
    let entries = search(&history, "");
    assert_eq!(urls(&entries), ["https://a.test/", "https://b.test/"]);
    assert_eq!(entries[0].visit_count, 2);
}

#[test]
fn reloading_a_page_is_the_same_visit() {
    let mut history = history();
    for minutes in [0, 1, 4] {
        visit(
            &mut history,
            "https://a.test/",
            "A",
            NOW.plus(minutes * MINUTE),
        );
    }
    let entries = search(&history, "");
    assert_eq!(entries[0].visit_count, 1);
    assert_eq!(entries[0].visited_at, NOW.plus(4 * MINUTE));
}

#[test]
fn a_title_that_comes_later_completes_the_visit() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "", NOW);
    let details = PageDetails {
        title: Some("Late title".into()),
        favicon: Some("https://a.test/icon.png".into()),
    };
    history.describe(ADA, "https://a.test/", &details).unwrap();
    let entries = search(&history, "late");
    assert_eq!(entries[0].title, "Late title");
    assert_eq!(
        entries[0].favicon.as_deref(),
        Some("https://a.test/icon.png")
    );
}

#[test]
fn a_page_without_a_title_keeps_the_one_it_had() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "Known", NOW);
    visit(&mut history, "https://a.test/", "", NOW.plus(HOUR));
    assert_eq!(search(&history, "")[0].title, "Known");
}

#[test]
fn describing_an_unknown_page_does_not_create_it() {
    let mut history = history();
    let details = PageDetails {
        title: Some("Ghost".into()),
        favicon: None,
    };
    history
        .describe(ADA, "https://ghost.test/", &details)
        .unwrap();
    assert!(search(&history, "").is_empty());
}

#[test]
fn profiles_do_not_see_each_other() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "Secret", NOW);
    assert!(history.suggest(BOB, "", 10).unwrap().is_empty());
    assert!(history.suggest(BOB, "secret", 10).unwrap().is_empty());
    let query = HistoryQuery {
        profile: BOB,
        ..query("secret")
    };
    assert!(history.search(&query).unwrap().entries.is_empty());
}

#[test]
fn imported_visits_join_those_already_known() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "Mine", NOW);
    let imported = |url: &str, count| ImportedVisit {
        url: url.into(),
        title: "Imported".into(),
        visited_at: Timestamp(NOW.0 - DAY),
        visit_count: count,
    };
    let visits = [
        imported("https://a.test/", 4),
        imported("https://b.test/", 0),
    ];
    history.import(ADA, &visits).unwrap();
    let entries = search(&history, "");
    assert_eq!(urls(&entries), ["https://a.test/", "https://b.test/"]);
    assert_eq!(entries[0].visit_count, 5);
    assert_eq!(entries[0].visited_at, NOW);
    assert_eq!(entries[1].visit_count, 1);
}

#[test]
fn history_is_there_after_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    visit(
        &mut SqliteHistory::open(&path).unwrap(),
        "https://a.test/",
        "A",
        NOW,
    );
    let history = SqliteHistory::open(&path).unwrap();
    assert_eq!(urls(&search(&history, "a")), ["https://a.test/"]);
}

#[test]
fn a_damaged_history_does_not_prevent_browsing() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    fs::write(&path, [b'?'; 5000]).unwrap();
    let mut history = SqliteHistory::open(&path).unwrap();
    visit(&mut history, "https://a.test/", "A", NOW);
    assert_eq!(search(&history, "").len(), 1);
}

#[test]
fn a_page_seen_again_later_takes_its_new_title() {
    let mut history = history();
    visit(&mut history, "https://news.test/", "Monday", NOW);
    visit(&mut history, "https://news.test/", "Tuesday", NOW.plus(DAY));
    let entries = search(&history, "tuesday");
    assert_eq!(entries.len(), 1);
    assert!(search(&history, "monday").is_empty());
}

#[test]
fn bringing_the_same_history_twice_changes_nothing() {
    let mut history = history();
    let visits = [ImportedVisit {
        url: "https://a.test/".into(),
        title: "A".into(),
        visited_at: NOW,
        visit_count: 4,
    }];
    history.import(ADA, &visits).unwrap();
    let before = search(&history, "");
    history.import(ADA, &visits).unwrap();
    assert_eq!(search(&history, ""), before);
    assert_eq!(before[0].visit_count, 4);
}

#[test]
fn a_count_has_no_limit_that_makes_the_history_unreadable() {
    let mut history = history();
    let visits = [ImportedVisit {
        url: "https://a.test/".into(),
        title: "A".into(),
        visited_at: NOW,
        visit_count: u32::MAX,
    }];
    history.import(ADA, &visits).unwrap();
    visit(&mut history, "https://a.test/", "A", NOW.plus(DAY));
    assert_eq!(search(&history, "")[0].visit_count, u32::MAX);
}
