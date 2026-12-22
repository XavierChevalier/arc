use super::*;

fn delete(history: &mut SqliteHistory, what: &HistoryDeletion) {
    history.delete(ADA, what).unwrap();
}

#[test]
fn one_page_can_be_forgotten() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "First", NOW);
    visit(&mut history, "https://b.test/", "Second", NOW);
    let id = search(&history, "first")[0].id;
    delete(&mut history, &HistoryDeletion::Entry(id));
    assert_eq!(urls(&search(&history, "")), ["https://b.test/"]);
    assert!(suggested(&history, "first").is_empty());
}

#[test]
fn a_page_visited_again_after_being_forgotten_gets_another_id() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "", NOW);
    let id = search(&history, "")[0].id;
    delete(&mut history, &HistoryDeletion::Entry(id));
    visit(&mut history, "https://b.test/", "", NOW);
    assert_ne!(search(&history, "")[0].id, id);
}

#[test]
fn forgetting_the_last_hour_keeps_older_visits_of_the_same_page() {
    let mut history = history();
    visit(&mut history, "https://old.test/", "Old", NOW.plus(-2 * DAY));
    visit(&mut history, "https://old.test/", "Old", NOW);
    visit(&mut history, "https://new.test/", "New", NOW);
    let last_hour = HistoryDeletion::Range {
        from: NOW.plus(-HOUR),
        until: NOW.plus(1),
    };
    delete(&mut history, &last_hour);
    let entries = search(&history, "");
    assert_eq!(urls(&entries), ["https://old.test/"]);
    assert_eq!(entries[0].visit_count, 1);
    assert_eq!(entries[0].visited_at, NOW.plus(-2 * DAY));
    assert_eq!(suggested(&history, "old"), ["https://old.test/"]);
}

#[test]
fn forgetting_a_host_includes_its_sub_domains_only() {
    let mut history = history();
    for url in [
        "https://bank.test/a",
        "https://www.bank.test/b",
        "https://notbank.test/",
        "https://bank.test.other/",
    ] {
        visit(&mut history, url, "", NOW);
    }
    delete(&mut history, &HistoryDeletion::Host("Bank.test".into()));
    let entries = search(&history, "");
    let mut left = urls(&entries);
    left.sort_unstable();
    assert_eq!(left, ["https://bank.test.other/", "https://notbank.test/"]);
}

#[test]
fn forgetting_everything_spares_the_other_profiles() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "", NOW);
    let theirs = Visit {
        profile: BOB,
        url: "https://b.test/".into(),
        title: "Bob".into(),
        at: NOW,
    };
    history.record(&theirs).unwrap();
    delete(&mut history, &HistoryDeletion::Everything);
    assert!(search(&history, "").is_empty());
    assert_eq!(history.suggest(BOB, "bob", 5).unwrap().len(), 1);
}

#[test]
fn nothing_forgotten_can_be_read_in_the_files() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let mut history = SqliteHistory::open(&path).unwrap();
    visit(&mut history, "https://ordinary.test/", "Ordinary", NOW);
    visit(
        &mut history,
        "https://clandestine.test/",
        "Clandestine",
        NOW,
    );
    visit(&mut history, "https://plain.test/", "Plain", NOW);
    delete(
        &mut history,
        &HistoryDeletion::Host("clandestine.test".into()),
    );
    assert_eq!(search(&history, "").len(), 2);
    for file in fs::read_dir(directory.path()).unwrap() {
        let bytes = fs::read(file.unwrap().path()).unwrap();
        let text = String::from_utf8_lossy(&bytes).to_lowercase();
        assert!(!text.contains("clandestine"));
    }
}

#[test]
fn icons_of_forgotten_pages_go_with_them() {
    let mut history = history();
    for host in ["kept", "gone"] {
        let (url, icon) = (
            format!("https://{host}.test/"),
            format!("https://{host}.test/i"),
        );
        visit(&mut history, &url, "", NOW);
        history.store_favicon(&icon, b"png", NOW.plus(DAY)).unwrap();
        let details = PageDetails {
            favicon: Some(icon),
            title: None,
        };
        history.describe(ADA, &url, &details).unwrap();
    }
    delete(&mut history, &HistoryDeletion::Host("gone.test".into()));
    assert!(
        history
            .favicon("https://kept.test/i", NOW)
            .unwrap()
            .is_some()
    );
    assert!(
        history
            .favicon("https://gone.test/i", NOW)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_page_left_open_counts_as_seen_until_its_last_reload() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "", NOW);
    visit(&mut history, "https://a.test/", "", NOW.plus(4 * MINUTE));
    let last_minutes = HistoryDeletion::Range {
        from: NOW.plus(2 * MINUTE),
        until: NOW.plus(HOUR),
    };
    delete(&mut history, &last_minutes);
    assert!(search(&history, "").is_empty());
}

#[test]
fn the_moments_of_the_visits_are_forgotten_with_the_page() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let mut history = SqliteHistory::open(&path).unwrap();
    visit(&mut history, "https://a.test/", "", NOW);
    visit(&mut history, "https://a.test/", "", NOW.plus(DAY));
    let id = search(&history, "")[0].id;
    delete(&mut history, &HistoryDeletion::Entry(id));
    drop(history);
    let file = rusqlite::Connection::open(path).unwrap();
    let sql = "SELECT count(*) FROM visits";
    let left: i64 = file.query_row(sql, [], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}
