use super::*;
use solstice_application::features::settings::EngineForm;
use solstice_domain::settings::{EngineDraft, EngineError, TemplateError};

fn form(browser: &Browser) -> Option<&EngineForm> {
    browser.state().settings_form.engine.as_ref()
}

fn draft(browser: &mut Browser, name: &str, keyword: &str, search_url: &str) {
    browser.send(SettingsCommand::DraftEngine(EngineDraft {
        name: name.into(),
        keyword: keyword.into(),
        search_url: search_url.into(),
        suggest_url: String::new(),
    }));
}

fn names(browser: &Browser) -> Vec<&str> {
    let engines = settings(browser).search_engines.iter();
    engines.map(|engine| engine.name.as_str()).collect()
}

#[test]
fn a_new_engine_joins_the_others() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::EditEngine(None));
    assert_eq!(form(&browser).unwrap().draft, EngineDraft::default());
    draft(
        &mut browser,
        "Crates",
        "cr",
        "https://crates.io/search?q=%s",
    );
    browser.send(SettingsCommand::SaveEngine);
    assert_eq!(form(&browser), None);
    assert_eq!(names(&browser).last(), Some(&"Crates"));
    let found = settings(&browser).engine_by_keyword("cr").unwrap();
    assert_eq!(found.search_address("x"), "https://crates.io/search?q=x");
}

#[test]
fn a_changed_engine_stays_at_its_place() {
    let mut browser = Browser::new();
    let first = settings(&browser).search_engines[0].clone();
    browser.send(SettingsCommand::EditEngine(Some(first.id.clone())));
    let shown = form(&browser).unwrap().draft.clone();
    assert_eq!(
        (shown.name, shown.search_url),
        (first.name, first.search_url)
    );
    draft(&mut browser, "Mine", "m", "https://mine.example/?q=%s");
    browser.send(SettingsCommand::SaveEngine);
    let changed = &settings(&browser).search_engines[0];
    assert_eq!(
        (changed.id.as_str(), changed.name.as_str()),
        (first.id.as_str(), "Mine")
    );
}

#[test]
fn a_mistake_is_explained_until_it_is_corrected() {
    let mut browser = Browser::new();
    let before = settings(&browser).clone();
    browser.send(SettingsCommand::EditEngine(None));
    draft(&mut browser, "Crates", "cr", "https://crates.io/search");
    assert_eq!(form(&browser).unwrap().problem, None, "not while typing");
    browser.send(SettingsCommand::SaveEngine);
    let missing = EngineError::SearchAddress(TemplateError::MissingQuery);
    assert_eq!(form(&browser).unwrap().problem, Some(missing));
    assert_eq!(settings(&browser), &before);
    draft(
        &mut browser,
        "Crates",
        "cr",
        "https://crates.io/search?q=%s",
    );
    assert_eq!(form(&browser).unwrap().problem, None);
}

#[test]
fn a_form_can_be_left() {
    let mut browser = Browser::new();
    let before = settings(&browser).clone();
    browser.send(SettingsCommand::EditEngine(None));
    draft(
        &mut browser,
        "Crates",
        "cr",
        "https://crates.io/search?q=%s",
    );
    browser.send(SettingsCommand::CancelEngine);
    assert_eq!(form(&browser), None);
    assert_eq!(settings(&browser), &before);
}

#[test]
fn removing_the_default_engine_makes_the_first_one_the_default() {
    let mut browser = Browser::new();
    let default = settings(&browser).default_search_engine.clone();
    browser.send(SettingsCommand::EditEngine(Some(default.clone())));
    browser.send(SettingsCommand::RemoveEngine(default.clone()));
    let settings = settings(&browser);
    assert_eq!(settings.engine(&default), None);
    assert_eq!(
        settings.default_search_engine,
        settings.search_engines[0].id
    );
    assert_eq!(form(&browser), None, "it was about the removed engine");
}

#[test]
fn the_last_engine_cannot_be_removed() {
    let mut browser = Browser::new();
    let ids: Vec<String> = settings(&browser)
        .search_engines
        .iter()
        .map(|engine| engine.id.clone())
        .collect();
    for id in ids {
        browser.send(SettingsCommand::RemoveEngine(id));
    }
    assert_eq!(settings(&browser).search_engines.len(), 1);
    change(&mut browser, |settings| settings.search_engines.clear());
    assert_eq!(settings(&browser).search_engines.len(), 1);
}
