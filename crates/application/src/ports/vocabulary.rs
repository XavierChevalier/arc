//! The few words the core writes into the data of the user, and those it searches in. They come
//! from the catalogue of the interface: the core has no text of its own.

use solstice_domain::library::UnitLanguage;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::shortcuts::{Platform, Shortcut};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Language {
    #[default]
    English,
    French,
}

impl Language {
    /// `locale` is the one of the system, such as `fr-CA`. English when we do not speak it.
    pub fn choose(preference: LanguagePreference, locale: &str) -> Self {
        match preference {
            LanguagePreference::English => Self::English,
            LanguagePreference::French => Self::French,
            LanguagePreference::System => {
                let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
                if language.eq_ignore_ascii_case("fr") {
                    Self::French
                } else {
                    Self::English
                }
            }
        }
    }
}

impl From<Language> for UnitLanguage {
    fn from(language: Language) -> Self {
        match language {
            Language::English => Self::English,
            Language::French => Self::French,
        }
    }
}

/// Names given to new things, and words of system notifications.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    DefaultProfile,
    DefaultSpace,
    PrivateSpace,
    NewProfile,
    NewSpace,
    NewFolder,
    NewLiveFolder,
    NewBoard,
    NewNote,
    ImportedFolder,
    /// Name of the file of exported bookmarks, without its extension.
    ExportFileName,
    /// Titles of the tabs that show a page of the browser.
    WelcomePage,
    SettingsPage,
    LibraryPage,
    /// Start of the name of a saved picture of a page.
    CaptureFileName,
    /// Titles of file dialogs.
    SaveFile,
    ChooseFile,
    /// Title of the dialog that puts pictures on a board.
    ChoosePictures,
    /// The kind of files shown in that dialog.
    PictureFiles,
    DownloadFinished,
    DownloadFailed,
    /// Title of the dialog of the system.
    ChooseDownloadFolder,
}

pub trait Vocabulary {
    /// The label of an action, from its `label_key`; `number` completes those that come in a
    /// series.
    fn action(&self, language: Language, label_key: &str, number: Option<u8>) -> String;

    fn text(&self, language: Language, text: &Text) -> String;

    /// Keys, with the names they have on the keyboards of a language.
    fn keys(&self, language: Language, shortcut: Shortcut, platform: Platform) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_the_system_is_followed_unless_the_user_chose() {
        use LanguagePreference as P;
        let cases = [
            (P::System, "fr-CA", Language::French),
            (P::System, "fr_FR.UTF-8", Language::French),
            (P::System, "de-DE", Language::English),
            (P::System, "", Language::English),
            (P::English, "fr-FR", Language::English),
            (P::French, "en-US", Language::French),
        ];
        for (preference, locale, expected) in cases {
            assert_eq!(Language::choose(preference, locale), expected, "{locale}");
        }
    }
}
