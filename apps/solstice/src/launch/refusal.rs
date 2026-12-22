//! Why the browser cannot run, said to whoever started it: from an icon, nobody sees the log.

use solstice_application::ports::storage::StorageError;
use solstice_application::ports::system::Preferences as _;
use solstice_application::ports::vocabulary::Language;
use solstice_domain::settings::LanguagePreference;
use solstice_engine::StartError;
use solstice_platform::{PreferencesWatcher, Reporter, show_alert};
use solstice_storage::Directories;
use solstice_views::Words;
use std::borrow::Cow;
use std::fs;
use std::path::Path;
use thiserror::Error;
use winit::error::EventLoopError;

/// Kept next to the data for whoever is asked for help, and where the desktop shows nothing.
const TRACE: &str = "refused-launch.txt";

#[derive(Debug, Error)]
pub(super) enum LaunchError {
    #[error("this user has no home directory")]
    NoHome,
    #[error("the data of the browser cannot be used: {0}")]
    Data(#[from] StorageError),
    /// The number of its process, if it left one.
    #[error("another browser uses the same data, and does not answer (process {0:?})")]
    Busy(Option<u32>),
    #[error("no desktop can be reached: {0}")]
    Desktop(#[from] EventLoopError),
    #[error("Chromium did not start: {0}")]
    Engine(#[from] StartError),
    #[error("{0}")]
    Stopped(String),
}

/// Says it everywhere it may be seen. Returns once the user read it.
pub(super) fn tell(error: &LaunchError, directories: Option<&Directories>) {
    tracing::error!(%error, "Solstice cannot run");
    let (reporter, _events) = Reporter::new(|| {});
    let locale = PreferencesWatcher::new(reporter).preferences().locale;
    // The choice of the user is among the data, which may be what cannot be read.
    let words = Words::new(Language::choose(LanguagePreference::System, &locale));
    let data = directories.map(Directories::data);
    let (title, text) = explain(error, words, data.unwrap_or(Path::new("")));
    if let Some(data) = data {
        let trace = format!("{title}\n\n{text}\n\n{error}\n");
        if let Err(error) = fs::write(data.join(TRACE), trace) {
            tracing::warn!(%error, "the reason is written nowhere else");
        }
    }
    show_alert(&title, &text);
}

/// A title, and what the user can do something about.
fn explain(
    error: &LaunchError,
    words: Words,
    data: &Path,
) -> (Cow<'static, str>, Cow<'static, str>) {
    let title = match error {
        LaunchError::Stopped(_) => words.launch_stopped(),
        _ => words.launch_refused(),
    };
    let text = match error {
        LaunchError::NoHome => words.launch_no_home(),
        LaunchError::Data(error) => {
            words.launch_data(&words.storage(error), &data.to_string_lossy())
        }
        LaunchError::Busy(Some(number)) => words.launch_busy_process(*number),
        LaunchError::Busy(None) => words.launch_busy(),
        LaunchError::Desktop(reason) => words.launch_desktop(&reason.to_string()),
        LaunchError::Engine(reason) => words.launch_engine(&reason.to_string()),
        LaunchError::Stopped(reason) => reason.clone().into(),
    };
    (title, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn explained(error: &LaunchError, language: Language) -> (String, String) {
        let (title, text) = explain(error, Words::new(language), Path::new("/home/ada/data"));
        (title.into_owned(), text.into_owned())
    }

    #[test]
    fn a_file_that_cannot_be_used_is_named_with_its_folder() {
        let error = LaunchError::Data(StorageError::AccessDenied("settings.json".into()));
        let (title, text) = explained(&error, Language::English);
        assert_eq!(title, "Solstice cannot start");
        assert_eq!(
            text,
            "Your data cannot be used: “settings.json” is not yours to change.\n\n\
             It is in /home/ada/data."
        );
    }

    #[test]
    fn a_browser_that_does_not_answer_is_named_by_its_process() {
        for language in [Language::English, Language::French] {
            let (_, text) = explained(&LaunchError::Busy(Some(4_321)), language);
            assert!(text.contains("4321"), "{text}");
            let (_, text) = explained(&LaunchError::Busy(None), language);
            assert!(!text.contains("None"), "{text}");
        }
    }
}
