use solstice_application::ports::vocabulary::{Language, Text, Vocabulary};
use solstice_domain::shortcuts::{Platform, Shortcut};

/// Short words that read well in assertions. Actions are named by their key.
#[derive(Clone, Copy, Debug, Default)]
pub struct TestWords;

impl Vocabulary for TestWords {
    fn action(&self, _language: Language, label_key: &str, number: Option<u8>) -> String {
        let words = label_key.trim_start_matches("action.").replace('-', " ");
        match number {
            Some(number) => format!("{words} {number}"),
            None => words,
        }
    }

    fn text(&self, language: Language, text: &Text) -> String {
        match (language, text) {
            (Language::French, _) => format!("{text:?} (fr)"),
            (Language::English, Text::DefaultProfile) => "Personal".into(),
            (Language::English, Text::DefaultSpace) => "Home".into(),
            (Language::English, Text::PrivateSpace) => "Private".into(),
            (Language::English, Text::NewFolder) => "New folder".into(),
            (Language::English, _) => format!("{text:?}"),
        }
    }

    fn keys(&self, _language: Language, shortcut: Shortcut, platform: Platform) -> String {
        shortcut.label(platform)
    }
}
