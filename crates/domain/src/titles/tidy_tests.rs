use super::*;
use proptest::prelude::*;

#[track_caller]
fn check(title: &str, address: &str, expected: &str) {
    assert_eq!(
        tidy_title(title, address),
        expected,
        "{title:?} at {address}"
    );
}

#[test]
fn the_name_of_the_site_is_removed_from_the_end() {
    for (title, address, expected) in [
        (
            "How to sort a map - Stack Overflow",
            "https://stackoverflow.com/q/1",
            "How to sort a map",
        ),
        (
            "Aube — Wikipédia",
            "https://fr.wikipedia.org/wiki/Aube",
            "Aube",
        ),
        (
            "Budget - Example Docs",
            "https://docs.example.com/d/1",
            "Budget",
        ),
        (
            "Rain | Weather | The Daily Dawn",
            "https://dailydawn.test/",
            "Rain | Weather",
        ),
    ] {
        check(title, address, expected);
    }
}

#[test]
fn the_name_of_the_site_is_removed_from_the_start() {
    check(
        "GitHub - ada/engine: Notes",
        "https://github.com/ada/engine",
        "ada/engine: Notes",
    );
    check("Example: a new day", "example.com", "a new day");
    check("Example.com : lampes", "https://www.example.com/", "lampes");
}

#[test]
fn the_name_of_the_site_stays_inside_a_title() {
    for title in [
        "Why Example failed",
        "Example and friends",
        "Examples - part 2",
    ] {
        check(title, "https://example.com/", title);
    }
}

#[test]
fn a_notification_counter_is_removed() {
    check("(3) Inbox", "https://mail.test/", "Inbox");
    check("(99+) [2] Inbox - Mail", "https://mail.test/", "Inbox");
    check("(1984) A novel", "https://books.test/", "(1984) A novel");
    check("(3)Inbox", "https://mail.test/", "(3)Inbox");
}

#[test]
fn separators_left_alone_are_removed() {
    check(
        " | Today  ·  | Tomorrow -",
        "https://a.test/",
        "Today | Tomorrow",
    );
    check("• Live", "https://a.test/", "Live");
    check("Jean-Paul 9:30", "https://a.test/", "Jean-Paul 9:30");
}

#[test]
fn a_repetition_is_said_once() {
    check("Dawn | Dawn - News", "https://a.test/", "Dawn - News");
}

#[test]
fn a_home_page_is_called_by_the_name_of_its_site() {
    for (title, expected) in [
        ("Example", "Example"),
        ("Home | Example", "Example"),
        ("Example - Official site", "Example"),
        ("Accueil - Example.com", "Example.com"),
        ("Home", "example.com"),
        ("Home - Welcome", "example.com"),
        ("(2)", "example.com"),
        ("", "example.com"),
    ] {
        check(title, "https://www.example.com/", expected);
    }
}

#[test]
fn formulas_next_to_a_real_title_are_removed() {
    check(
        "Home - Our opening hours",
        "https://a.test/",
        "Our opening hours",
    );
}

#[test]
fn something_is_shown_whatever_is_missing() {
    check("Notes", "", "Notes");
    check("Home", "", "Home");
    check("", "about:blank", "about:blank");
    check("\u{200b}\n", "", NOTHING);
}

#[test]
fn invisible_characters_are_removed() {
    check("\u{202e}Sun\u{200b}rise\t today", "", "Sunrise today");
}

#[test]
fn no_formula_is_longer_than_what_is_looked_at() {
    let letters = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count();
    let longest = BOILERPLATE.iter().map(|text| letters(text)).max();
    assert!(longest.is_some_and(|longest| longest <= LONGEST_BOILERPLATE));
}

#[test]
fn a_formula_is_recognised_among_signs() {
    check(
        "*** Home!!! ... (((page))) ***",
        "https://example.com/",
        "example.com",
    );
}

fn any_title() -> impl Strategy<Value = String> {
    "(Example|Home|\\(3\\)|\\[9\\+\\]|Dawn|Docs|: |:|-|\\||·| |é){0,14}"
}

proptest! {
    #[test]
    fn a_title_is_never_empty(title in any::<String>(), address in any::<String>()) {
        prop_assert!(!tidy_title(&title, &address).trim().is_empty());
    }

    #[test]
    fn tidying_twice_changes_nothing(title in any_title()) {
        for address in ["https://docs.example.com/dawn", ""] {
            let once = tidy_title(&title, address);
            prop_assert_eq!(tidy_title(&once, address), once);
        }
    }

    #[test]
    fn a_title_never_grows(title in any_title()) {
        let tidied = tidy_title(&title, "https://example.com/");
        prop_assert!(tidied.len() <= title.len().max("example.com".len()));
    }
}
