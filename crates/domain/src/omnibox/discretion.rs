//! What must stay on this computer while the user types.
//!
//! Suggestions are asked at each letter, long before the user decides anything: the search engine
//! would read the beginning of every address, and whatever was pasted by mistake. Holding back a
//! few innocent words costs a suggestion; letting a secret go cannot be undone.

use crate::web_address::{TypedInput, TypingContext, classify, host_of, is_local_host};

/// Card numbers, account numbers and the like. No engine completes them anyway.
const DIGITS_OF_A_NUMBER_THAT_MATTERS: usize = 13;
/// Letters and digits mixed over this length are a key or a token, not a word.
const SHORTEST_KEY: usize = 16;
/// With every kind of character, less is enough to look like a password.
const SHORTEST_PASSWORD: usize = 8;
/// Before this, "local" is only a word.
const START_OF_LOCALHOST: &str = "localh";

/// Whether the text holds something that is nobody else's business, even for somebody who chose a
/// search engine: the address of a document, a file, a machine of the local network, a secret.
pub(super) fn is_confidential(text: &str, context: TypingContext<'_>) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    // Whoever pastes several lines did not mean to ask a question.
    text.trim().contains('\n')
        || digits >= DIGITS_OF_A_NUMBER_THAT_MATTERS
        || text
            .split_whitespace()
            .any(|word| leads_somewhere_private(word, context) || looks_like_a_secret(word))
}

/// Whether the text may be the beginning of an address, which the next letters will tell. Only a
/// single word can be.
pub(super) fn may_become_an_address(text: &str) -> bool {
    let text = text.trim();
    if text.contains(char::is_whitespace) {
        return false;
    }
    let after_first = text.chars().skip(1);
    let is_dotted = text
        .trim_end_matches('.')
        .contains('.')
        // "127." is on its way to an address, "etc." is not.
        || text.starts_with(|c: char| c.is_ascii_digit()) && text.ends_with('.');
    let lower = text.to_ascii_lowercase();
    is_dotted
        || text.contains(['/', '\\', ':', '='])
        || after_first.into_iter().any(|c| c == '@')
        || text.starts_with(['[', '~'])
        // The first number of an address such as 127.0.0.1.
        || text.parse::<u8>().is_ok()
        || (lower.starts_with(START_OF_LOCALHOST) && "localhost".starts_with(&lower))
}

fn leads_somewhere_private(word: &str, context: TypingContext<'_>) -> bool {
    let word = word.trim_matches(['"', '\'', '(', ')', '<', '>', ',', ';']);
    if word.contains("://") || word.starts_with("~/") || word.starts_with("\\\\") {
        return true;
    }
    match classify(word, context) {
        TypedInput::File(_) | TypedInput::External(_) | TypedInput::Internal(_) => true,
        // The name of a public site says nothing; what comes after it may.
        TypedInput::Address(url) => {
            word.contains(['/', '?', '#', '@'])
                || host_of(&url).is_none_or(|host| is_local_host(&host))
        }
        TypedInput::Search(_) => is_mail_address(word),
    }
}

fn is_mail_address(word: &str) -> bool {
    word.split_once('@')
        .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'))
}

fn looks_like_a_secret(word: &str) -> bool {
    let has = |kind: fn(char) -> bool| word.chars().any(kind);
    let has_digit = has(|c| c.is_ascii_digit());
    let is_mixed = has_digit && has(char::is_alphabetic);
    let length = word.chars().count();
    let has_every_kind = is_mixed
        && has(char::is_lowercase)
        && has(char::is_uppercase)
        && has(|c| c.is_ascii_punctuation());
    (is_mixed && length >= SHORTEST_KEY) || (has_every_kind && length >= SHORTEST_PASSWORD)
}

#[cfg(test)]
mod tests {
    use crate::omnibox::{Candidates, CommandBarMode, OmniboxRequest, remote_query};
    use crate::settings::Settings;
    use proptest::prelude::*;

    /// What the search engine reads when this text is in the command bar.
    fn told(text: &str, engine: Option<&str>) -> Option<String> {
        let engines = Settings::default().search_engines;
        let candidates = Candidates {
            engines: &engines,
            default_engine: "google",
            ..Candidates::default()
        };
        let request = OmniboxRequest {
            text,
            mode: CommandBarMode::NewTab,
            engine,
            home: Some("/home/ada"),
            ..OmniboxRequest::default()
        };
        remote_query(&request, &candidates).map(|asked| asked.query)
    }

    #[test]
    fn no_beginning_of_an_address_is_told_once_it_shows_that_it_is_one() {
        // The address, and how much of it is a word like any other.
        let addresses = [
            ("127.0.0.1:8099/admin", 0),
            ("192.168.1.20/setup", 0),
            ("localhost:3000/secret", 5),
            ("[::1]:8080", 0),
            ("https://intranet/secret", 5),
            ("intranet:8080/secret", 8),
            ("intranet/secret", 8),
            ("wiki.corp.internal/plans", 5),
            ("example.com/private?token=1", 8),
            ("/home/ada/secret.txt", 0),
            ("~/secret.txt", 0),
            ("C:\\Users\\Ada\\secret.txt", 1),
            ("\\\\server\\share", 0),
            ("ada:secret@example.com", 3),
            ("ada@example.com", 3),
            ("mailto:ada@example.com", 6),
        ];
        for (address, innocent) in addresses {
            for end in innocent + 1..=address.len() {
                let typed = &address[..end];
                assert_eq!(told(typed, None), None, "{typed}");
            }
        }
    }

    #[test]
    fn words_are_still_completed() {
        for text in [
            "rust",
            "rust book",
            "local",
            "local weather",
            "météo",
            "pourquoi ?",
            "AT&T",
            "c++",
            "#rust",
            "etc.",
            "what is 127.5 usd in euros",
            "python 3.13 release notes",
            "iPhone15",
            "2048",
            "amazon.com customer service",
            "win $100",
        ] {
            assert_eq!(told(text, None).as_deref(), Some(text), "{text}");
        }
    }

    #[test]
    fn a_secret_pasted_among_words_or_alone_is_not_told() {
        for text in [
            "https://example.com/doc?key=abc what is this",
            "see <https://example.com/doc>",
            "why is 192.168.1.20 slow",
            "nas.local unreachable",
            "example.com/reset?token=1 expired",
            "/home/ada/taxes.pdf cannot be opened",
            "write to ada@example.com",
            "AKIAIOSFODNN7EXAMPLE",
            "my key is sk-ab12cd34ef56gh78",
            "0b7f2f8e-5a5c-4a7c-9d3e-2f1f0a9b8c7d",
            "Tr0ub4dor&3",
            "4111 1111 1111 1111",
            "FR76 3000 6000 0112 3456 7890 189",
            "first line\nsecond line",
        ] {
            assert_eq!(told(text, None), None, "{text}");
            assert_eq!(told(text, Some("bing")), None, "{text}, engine chosen");
        }
    }

    proptest! {
        #[test]
        fn an_address_of_a_document_is_never_told(
            host in "[a-z]{1,8}(\\.[a-z]{2,6}){0,2}",
            path in "[a-zA-Z0-9/=_-]{0,20}",
            engine in prop::option::of(Just("bing")),
        ) {
            let address = format!("http://{host}/{path}");
            prop_assert_eq!(told(&address, engine), None);
        }
    }
}
