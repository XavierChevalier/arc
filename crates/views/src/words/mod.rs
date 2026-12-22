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
mod launch;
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
}
