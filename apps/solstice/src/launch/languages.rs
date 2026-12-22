/// The languages announced to sites: that of the user, then English, which most sites know.
pub(super) fn accepted_languages(locale: &str) -> Vec<String> {
    let language = locale.split(['-', '_']).next().unwrap_or(locale);
    let mut languages: Vec<String> = Vec::new();
    for candidate in [locale, language, "en-US", "en"] {
        let is_new = !candidate.is_empty() && languages.iter().all(|known| known != candidate);
        if is_new {
            languages.push(candidate.to_owned());
        }
    }
    languages
}

#[cfg(test)]
mod tests {
    use super::accepted_languages;

    #[test]
    fn the_language_of_the_user_comes_first() {
        assert_eq!(accepted_languages("fr-CA"), ["fr-CA", "fr", "en-US", "en"]);
    }

    #[test]
    fn english_is_not_repeated() {
        assert_eq!(accepted_languages("en-US"), ["en-US", "en"]);
        assert_eq!(accepted_languages("en"), ["en", "en-US"]);
    }
}
