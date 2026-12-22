//! Every word of the interface, in English and in French. Each file covers a part of the screens.
//!
//! ```ignore
//! words! {
//!     /// Under the pinned tabs.
//!     new_tab => "New tab" | "Nouvel onglet";
//!     tabs_in(name: &str, count: usize) => "{count} tabs in {name}" | "{count} onglets dans {name}";
//! }
//! view.words.new_tab()
//! ```

mod actions;
mod boards;
mod command_bar;
mod glyphs;
mod keys;
mod library;
mod menus;
mod messages;
mod names;
mod overlays;
mod passwords;
mod prompts;
mod settings;
mod sidebar;
mod stage;
mod tweaks;
mod welcome;

use solstice_application::ports::vocabulary::{Language, Text, Vocabulary};
use solstice_domain::shortcuts::{Platform, Shortcut};

/// The words of one language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    language: Language,
}

impl Words {
    pub const fn new(language: Language) -> Self {
        Self { language }
    }

    pub const fn language(self) -> Language {
        self.language
    }
}

/// Declares methods of [`Words`]. Arguments are written `{name}` in both languages.
macro_rules! words {
    ($($(#[$doc:meta])* $name:ident $(($($argument:ident: $type:ty),+ $(,)?))? => $english:literal | $french:literal;)+) => {
        impl $crate::words::Words {
            $(
                $(#[$doc])*
                pub fn $name(self $($(, $argument: $type)+)?) -> std::borrow::Cow<'static, str> {
                    use solstice_application::ports::vocabulary::Language;
                    match self.language() {
                        Language::English => $crate::words::words!(@text $english $($($argument)+)?),
                        Language::French => $crate::words::words!(@text $french $($($argument)+)?),
                    }
                }
            )+
        }
    };
    (@text $text:literal) => { std::borrow::Cow::Borrowed($text) };
    (@text $text:literal $($argument:ident)+) => { std::borrow::Cow::Owned(format!($text)) };
}
pub(crate) use words;

/// Gives the core the few words it needs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Catalogue;

impl Vocabulary for Catalogue {
    fn action(&self, language: Language, label_key: &str, number: Option<u8>) -> String {
        Words::new(language).action(label_key, number).into_owned()
    }

    fn text(&self, language: Language, text: &Text) -> String {
        Words::new(language).name(text).into_owned()
    }

    fn keys(&self, language: Language, shortcut: Shortcut, platform: Platform) -> String {
        Words::new(language).keys(shortcut, platform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    words! {
        greeting => "Hello" | "Bonjour";
        files_in(folder: &str, count: usize) => "{count} files in {folder}" | "{count} fichiers dans {folder}";
    }

    #[test]
    fn words_come_in_the_language_of_the_interface() {
        assert_eq!(Words::new(Language::English).greeting(), "Hello");
        assert_eq!(Words::new(Language::French).greeting(), "Bonjour");
    }

    #[test]
    fn arguments_take_their_place_in_the_sentence() {
        let words = Words::new(Language::French);
        assert_eq!(words.files_in("Photos", 3), "3 fichiers dans Photos");
    }

    /// The files of this directory, without their tests and their comments.
    fn sources() -> Vec<String> {
        let mut directories = vec![format!("{}/src/words", env!("CARGO_MANIFEST_DIR"))];
        let mut sources = Vec::new();
        while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    directories.push(path.to_str().unwrap().to_owned());
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap_or_default();
                let lines = code.lines();
                let lines = lines.filter(|line| !line.trim_start().starts_with("//"));
                sources.push(lines.collect::<Vec<_>>().join("\n"));
            }
        }
        sources
    }

    /// The texts between quotes, each with whether it is the French one of a pair.
    fn written() -> Vec<(bool, String)> {
        let mut found = Vec::new();
        for source in sources() {
            // None of these texts contains a quote.
            let mut parts = source.split('"');
            let mut before = parts.next().unwrap_or_default();
            while let (Some(text), Some(after)) = (parts.next(), parts.next()) {
                let text = text.replace("\\u{a0}", "\u{a0}");
                found.push((before.trim_end().ends_with('|'), text));
                before = after;
            }
        }
        assert!(found.len() > 1_000, "the texts are written in another way");
        found
    }

    #[test]
    fn signs_never_go_to_the_next_line_alone() {
        const PLAIN: [&str; 7] = [" ?", " !", " ;", " :", " »", "« ", " …"];
        for (_, text) in written() {
            assert!(!PLAIN.iter().any(|sign| text.contains(sign)), "{text}");
        }
    }

    #[test]
    fn french_sets_its_signs_apart() {
        for (_, text) in written().into_iter().filter(|(is_french, _)| *is_french) {
            let addresses = text.replace("://", "").replace("::", "");
            let mut before = ' ';
            for sign in addresses.chars() {
                let is_apart = before == '\u{a0}';
                assert!(!"?!;:»".contains(sign) || is_apart, "{text}");
                assert!(before != '«' || sign == '\u{a0}', "{text}");
                before = sign;
            }
        }
    }

    #[test]
    fn apostrophes_and_dots_are_those_of_a_printer() {
        for (_, text) in written() {
            assert!(!text.contains('\'') && !text.contains("..."), "{text}");
        }
    }
}
