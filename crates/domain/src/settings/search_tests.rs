use super::*;
use proptest::prelude::*;
use url::Url;

fn engine(search_url: &str) -> SearchEngine {
    SearchEngine {
        id: "x".into(),
        name: "X".into(),
        keyword: "x".into(),
        search_url: search_url.into(),
        suggest_url: Some("https://x.org/s/%s".into()),
    }
}

fn draft() -> EngineDraft {
    EngineDraft {
        name: "Crates".into(),
        keyword: "cr".into(),
        search_url: "https://crates.io/search?q=%s".into(),
        suggest_url: String::new(),
    }
}

#[test]
fn the_query_is_encoded_for_the_place_where_it_goes() {
    assert_eq!(
        engine("https://x.org/?q=%s&l=en").search_address("c++ & café"),
        "https://x.org/?q=c%2B%2B+%26+caf%C3%A9&l=en"
    );
    assert_eq!(
        engine("https://x.org/wiki/%s").search_address("New York?"),
        "https://x.org/wiki/New%20York%3F"
    );
    assert_eq!(
        engine("https://x.org/?a#q=%s").search_address("a b"),
        "https://x.org/?a#q=a%20b"
    );
    assert_eq!(
        engine("https://x.org/").suggest_address("a b").as_deref(),
        Some("https://x.org/s/a%20b")
    );
}

#[test]
fn an_engine_without_suggestions_has_no_address_for_them() {
    let engine = SearchEngine {
        suggest_url: None,
        ..engine("https://x.org/%s")
    };
    assert_eq!(engine.suggest_address("a"), None);
}

#[test]
fn a_removed_default_engine_is_replaced_by_the_first_one() {
    let mut settings = Settings::default();
    assert_eq!(settings.default_engine().unwrap().id, "duckduckgo");
    settings.default_search_engine = "gone".into();
    assert_eq!(settings.default_engine(), settings.search_engines.first());
    settings.search_engines.clear();
    assert_eq!(settings.default_engine(), None);
}

#[test]
fn an_engine_is_found_by_its_keyword_in_any_case() {
    let settings = Settings::default();
    assert_eq!(settings.engine_by_keyword(" YT ").unwrap().id, "youtube");
    assert_eq!(settings.engine_by_keyword("nope"), None);
    assert_eq!(settings.engine_by_keyword(""), None);
}

#[test]
fn a_new_engine_is_tidied() {
    let settings = Settings::default();
    let engine = settings
        .check_engine(
            &EngineDraft {
                name: " Crates ".into(),
                keyword: " CR ".into(),
                search_url: "crates.io/search?q={searchTerms}".into(),
                suggest_url: " https://crates.io/suggest/%s ".into(),
            },
            None,
        )
        .unwrap();
    assert_eq!(
        engine,
        SearchEngine {
            id: "cr".into(),
            name: "Crates".into(),
            keyword: "CR".into(),
            search_url: "https://crates.io/search?q=%s".into(),
            suggest_url: Some("https://crates.io/suggest/%s".into()),
        }
    );
}

#[test]
fn a_new_engine_never_takes_the_id_of_another() {
    let mut settings = Settings::default();
    let first = settings.check_engine(&draft(), None).unwrap();
    settings.search_engines.push(SearchEngine {
        keyword: "other".into(),
        ..first
    });
    assert_eq!(settings.check_engine(&draft(), None).unwrap().id, "cr-2");
}

#[test]
fn a_mistake_in_the_form_is_explained() {
    let settings = Settings::default();
    let check = |change: fn(&mut EngineDraft)| {
        let mut draft = draft();
        change(&mut draft);
        settings.check_engine(&draft, None).unwrap_err()
    };
    assert_eq!(check(|d| d.name = " ".into()), EngineError::MissingName);
    assert_eq!(check(|d| d.keyword.clear()), EngineError::MissingKeyword);
    assert_eq!(
        check(|d| d.keyword = "a b".into()),
        EngineError::KeywordWithSpaces
    );
    assert_eq!(
        check(|d| d.keyword = "W".into()),
        EngineError::KeywordTaken {
            engine: "Wikipedia".into()
        }
    );
    for (url, error) in [
        ("https://x.org/?q=", TemplateError::MissingQuery),
        ("some words %s", TemplateError::NotAnAddress),
        ("javascript:alert('%s')", TemplateError::NotAnAddress),
        ("https://%s.org/", TemplateError::NotAnAddress),
        ("about:blank", TemplateError::NotAnAddress),
        ("", TemplateError::NotAnAddress),
    ] {
        let mut draft = draft();
        draft.search_url = url.into();
        assert_eq!(
            settings.check_engine(&draft, None),
            Err(EngineError::SearchAddress(error)),
            "{url}"
        );
    }
    assert_eq!(
        check(|d| d.suggest_url = "https://x.org/".into()),
        EngineError::SuggestAddress(TemplateError::MissingQuery)
    );
}

#[test]
fn an_engine_keeps_its_id_and_may_keep_its_keyword_when_edited() {
    let settings = Settings::default();
    let edited = EngineDraft {
        keyword: "w".into(),
        ..draft()
    };
    let engine = settings.check_engine(&edited, Some("wikipedia")).unwrap();
    assert_eq!(engine.id, "wikipedia");
}

#[test]
fn an_opensearch_answer_gives_its_completions() {
    assert_eq!(
        parse_suggestions(r#"["ru",["rust"," rust book ","rust",3,""],["d"],{"x":1}]"#).unwrap(),
        ["rust", "rust book"]
    );
    assert_eq!(parse_suggestions(r#"["ru",[]]"#).unwrap(), [""; 0]);
}

#[test]
fn an_answer_in_another_format_is_an_error() {
    assert!(matches!(
        parse_suggestions("<html>"),
        Err(SuggestionsError::Json(_))
    ));
    for json in ["{}", "[]", r#"["ru"]"#, r#"["ru","rust"]"#, "3"] {
        assert!(
            matches!(parse_suggestions(json), Err(SuggestionsError::Format)),
            "{json}"
        );
    }
}

#[test]
fn a_flood_of_suggestions_is_cut() {
    let words: Vec<String> = (0..500)
        .map(|n| format!("{n}{}", "x".repeat(999)))
        .collect();
    let suggestions = parse_suggestions(&serde_json::json!(["q", words]).to_string()).unwrap();
    assert_eq!(suggestions.len(), MAX_SUGGESTIONS);
    assert!(suggestions.iter().all(|s| s.len() <= MAX_SUGGESTION_CHARS));
}

proptest! {
    #[test]
    fn the_engine_receives_exactly_what_was_typed(query in "\\PC{0,30}") {
        let address = engine("https://x.org/find?lang=en&q=%s#top").search_address(&query);
        let url = Url::parse(&address).unwrap();
        let received = url.query_pairs().find(|(name, _)| name == "q").unwrap().1.into_owned();
        prop_assert_eq!(received, query.trim());
        prop_assert_eq!(url.fragment(), Some("top"));
    }

    #[test]
    fn a_query_in_the_path_cannot_leave_its_place(query in "\\PC{1,30}") {
        let address = engine("https://x.org/wiki/%s/end").search_address(&query);
        let url = Url::parse(&address).unwrap();
        prop_assert_eq!(url.host_str(), Some("x.org"));
        prop_assert!(url.query().is_none() && url.fragment().is_none());
        // `.` and `..` are resolved like in any address.
        if !matches!(query.trim(), "." | "..") {
            prop_assert!(url.path().starts_with("/wiki/") && url.path().ends_with("/end"));
        }
    }
}
