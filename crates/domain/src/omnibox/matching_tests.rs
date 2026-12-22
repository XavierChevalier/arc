use super::*;
use proptest::prelude::*;

fn highlighted(query: &str, text: &str) -> Option<String> {
    match_text(query, text).map(|found| {
        let parts: Vec<&str> = found.ranges.iter().map(|r| &text[r.clone()]).collect();
        parts.join("|")
    })
}

fn score(query: &str, text: &str) -> f32 {
    match_text(query, text).map_or(0.0, |found| found.score)
}

#[test]
fn the_matched_letters_are_exposed() {
    for (query, text, expected) in [
        ("rust", "The Rust Book", "Rust"),
        ("book rust", "The Rust Book", "Rust|Book"),
        ("ELEP", "Un éléphant", "élép"),
        ("oeuvre", "Chef-d'œuvre", "œuvre"),
        ("gh", "GitHub", "G|H"),
        ("githb", "github", "gith|b"),
        ("tokyo 東", "東京 Tokyo", "東|Tokyo"),
        ("st", "stats", "st"),
    ] {
        assert_eq!(
            highlighted(query, text).as_deref(),
            Some(expected),
            "{query} in {text}"
        );
    }
}

#[test]
fn every_word_is_required() {
    assert_eq!(match_text("rust cooking", "The Rust Book"), None);
    assert_eq!(match_text("", "The Rust Book"), None);
    assert_eq!(match_text("  ", "The Rust Book"), None);
}

#[test]
fn scattered_letters_are_a_coincidence() {
    assert_eq!(match_text("news", "nearly everything we saw is gone"), None);
    assert_eq!(
        match_text("u", "rust"),
        None,
        "one letter must start a word"
    );
    assert_eq!(
        match_text("us", "rust"),
        None,
        "two letters inside a word are noise"
    );
    assert!(match_text("ust", "rust").is_some());
}

#[test]
fn better_resemblance_scores_higher() {
    let query = "rust";
    let order = [
        "Rust",
        "The Rust Book",
        "Rustacean",
        "The Rustacean",
        "Thrust",
        "Run it fast",
    ];
    let scores: Vec<f32> = order.iter().map(|text| score(query, text)).collect();
    assert!((scores[0] - 1.0).abs() < 1e-6, "{scores:?}");
    for pair in scores.windows(2) {
        assert!(pair[0] > pair[1], "{scores:?}");
    }
}

#[test]
fn a_word_may_be_found_in_any_field() {
    let found = Query::new("docs rust")
        .match_fields(&[("Rust documentation", 1.0), ("docs.rs/std", 0.9)])
        .unwrap();
    assert_eq!(format!("{:?}", found.ranges), "[[0..4], [0..4]]");
}

proptest! {
    #[test]
    fn ranges_are_sorted_disjoint_and_on_characters(
        query in "[a-eé ]{0,6}",
        text in "[a-eA-Eéœ /.]{0,30}",
    ) {
        if let Some(found) = match_text(&query, &text) {
            prop_assert!(found.score > 0.0 && found.score <= 1.0);
            for pair in found.ranges.windows(2) {
                prop_assert!(pair[0].end < pair[1].start);
            }
            for range in found.ranges {
                prop_assert!(!text[range].is_empty());
            }
        }
    }

    #[test]
    fn a_text_always_matches_its_own_words(text in "[a-zé]{1,8}( [a-zé]{1,8}){0,3}") {
        prop_assert!(match_text(&text, &text).is_some());
        let backwards: Vec<&str> = text.rsplit(' ').collect();
        prop_assert!(match_text(&backwards.join(" "), &text).is_some());
        prop_assert!(match_text(&text.to_uppercase(), &text).is_some());
    }

    #[test]
    fn any_text_can_be_matched(query in "\\PC{0,12}", text in "\\PC{0,40}") {
        let _ = match_text(&query, &text);
    }
}
