//! The language of the user, from the variables every Linux program reads.

use std::ffi::OsString;

/// A language tag such as `fr-CA`.
pub(super) fn from_environment(variable: impl Fn(&str) -> Option<OsString>) -> String {
    let read = |name: &str| {
        variable(name)
            .and_then(|value| value.into_string().ok())
            .filter(|value| !value.is_empty())
    };
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(&read)
        .and_then(|value| tag(&value));
    // `LANGUAGE` lists preferences, but counts for nothing in the "C" locale.
    let preferred = || tag(read("LANGUAGE")?.split(':').next()?);
    match locale {
        Some(locale) => preferred().unwrap_or(locale),
        None => "en-US".into(),
    }
}

/// `fr_CA.UTF-8@euro` gives `fr-CA`; `C` and `POSIX` give nothing.
fn tag(locale: &str) -> Option<String> {
    let name = locale.split(['.', '@']).next()?;
    let mut parts = name.split(['_', '-']);
    let language = parts.next().filter(|language| {
        (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_alphabetic())
    })?;
    let language = language.to_ascii_lowercase();
    match parts.next().filter(|region| !region.is_empty()) {
        Some(region) => Some(format!("{language}-{}", region.to_ascii_uppercase())),
        None => Some(language),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(variables: &[(&str, &str)]) -> String {
        from_environment(|name| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.into())
        })
    }

    #[test]
    fn the_most_specific_variable_wins() {
        assert_eq!(locale(&[("LANG", "fr_CA.UTF-8")]), "fr-CA");
        let both = [("LANG", "fr_FR.UTF-8"), ("LC_ALL", "de_DE@euro")];
        assert_eq!(locale(&both), "de-DE");
        let preferred = [("LANG", "en_US.UTF-8"), ("LANGUAGE", "fr:en")];
        assert_eq!(locale(&preferred), "fr");
    }

    #[test]
    fn a_system_without_language_speaks_english() {
        assert_eq!(locale(&[]), "en-US");
        assert_eq!(locale(&[("LANG", "C.UTF-8"), ("LANGUAGE", "fr")]), "en-US");
        assert_eq!(locale(&[("LC_ALL", ""), ("LANG", "POSIX")]), "en-US");
    }
}
