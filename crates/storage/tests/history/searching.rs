use super::*;

#[test]
fn accents_and_case_do_not_matter() {
    let mut history = history();
    visit(
        &mut history,
        "https://a.test/",
        "Crème brûlée à la vanille",
        NOW,
    );
    for text in ["creme brulee", "CRÈME", "vanille CREME", "brû"] {
        assert_eq!(search(&history, text).len(), 1, "{text}");
    }
}

#[test]
fn the_last_letters_of_words_may_be_missing() {
    let mut history = history();
    visit(
        &mut history,
        "https://docs.test/guide",
        "Handbook of sailing",
        NOW,
    );
    for text in ["hand", "sail hand", "doc gui", "h"] {
        assert_eq!(search(&history, text).len(), 1, "{text}");
    }
    assert!(search(&history, "hand cooking").is_empty());
}

#[test]
fn an_address_is_found_however_it_is_typed() {
    let mut history = history();
    visit(
        &mut history,
        "https://www.example.com/path/to?q=1",
        "Page",
        NOW,
    );
    for text in [
        "example.com",
        "https://www.example.com/path",
        "www.exam",
        "example.com/path/to",
    ] {
        assert_eq!(search(&history, text).len(), 1, "{text}");
    }
}

#[test]
fn a_renamed_page_is_no_longer_found_by_its_old_title() {
    let mut history = history();
    visit(&mut history, "https://a.test/", "Loading", NOW);
    visit(
        &mut history,
        "https://a.test/",
        "Dashboard",
        NOW.plus(MINUTE),
    );
    assert!(search(&history, "loading").is_empty());
    assert_eq!(search(&history, "dashboard").len(), 1);
}

#[test]
fn following_the_pages_of_results_visits_everything_once() {
    let mut history = history();
    for index in 0..25 {
        let url = format!("https://site.test/{index}");
        // Several at the same instant, as after an import.
        visit(&mut history, &url, "Site", NOW.plus(index / 4 * HOUR));
    }
    for text in ["", "site"] {
        let mut found = Vec::new();
        let mut after = None;
        loop {
            let page = history
                .search(&HistoryQuery {
                    limit: 4,
                    after,
                    ..query(text)
                })
                .unwrap();
            assert!(page.entries.len() <= 4);
            found.extend(page.entries);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        assert_eq!(found.len(), 25);
        assert!(found.is_sorted_by_key(|e| std::cmp::Reverse((e.visited_at, e.id))));
    }
}

#[test]
fn suggestions_put_habits_before_accidents() {
    let mut history = history();
    for day in 0..10 {
        let at = NOW.plus(-day * DAY - HOUR);
        visit(&mut history, "https://news.test/", "News", at);
    }
    visit(&mut history, "https://newton.test/", "Newton", NOW);
    let expected = ["https://news.test/", "https://newton.test/"];
    assert_eq!(suggested(&history, "new"), expected);
    assert_eq!(suggested(&history, ""), expected);
}

proptest! {
    #[test]
    fn anything_can_be_typed(text in "\\PC{0,24}") {
        let mut history = history();
        visit(&mut history, "https://a.test/", &text, NOW);
        prop_assert!(history.search(&query(&text)).is_ok());
        prop_assert!(history.suggest(ADA, &text, 5).is_ok());
    }

    #[test]
    fn a_page_is_found_by_the_start_of_any_word_of_its_title(
        words in prop::collection::vec("[a-zA-Zàéîôüç]{1,10}", 1..6),
        chosen: prop::sample::Index,
        length in 1usize..10,
    ) {
        let mut history = history();
        visit(&mut history, "https://a.test/", &words.join(" "), NOW);
        let start: String = chosen.get(&words).chars().take(length).collect();
        prop_assert_eq!(search(&history, &start).len(), 1);
    }
}

#[test]
fn a_last_page_that_is_full_leads_to_no_other() {
    let mut history = history();
    for name in ["a", "b"] {
        visit(&mut history, &format!("https://{name}.test/"), "", NOW);
    }
    let found = |limit| {
        let page = history.search(&HistoryQuery { limit, ..query("") });
        let page = page.unwrap();
        (page.entries.len(), page.next.is_some())
    };
    assert_eq!(found(1), (1, true));
    assert_eq!(found(2), (2, false));
}
