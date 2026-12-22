//! When do two rows lead to the same place?

use crate::web_address::brief_address;
use std::borrow::Cow;

/// The part of an address that tells pages apart: neither the scheme, nor `www.`, nor a final
/// slash make a different page often enough to deserve a second row.
pub(super) fn address_key(url: &str) -> Cow<'_, str> {
    let trimmed = |text: &str| {
        text.trim_end_matches(['#', '?'])
            .trim_end_matches('/')
            .len()
    };
    match brief_address(url) {
        Cow::Borrowed(brief) => Cow::Borrowed(&brief[..trimmed(brief)]),
        Cow::Owned(mut brief) => {
            brief.truncate(trimmed(&brief));
            Cow::Owned(brief)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_differences_do_not_make_another_page() {
        for url in [
            "https://example.com/a",
            "http://www.example.com/a/",
            "https://example.com/a#",
            "https://EXAMPLE.com/a?",
        ] {
            assert_eq!(address_key(url), "example.com/a", "{url}");
        }
    }

    #[test]
    fn a_query_or_a_fragment_makes_another_page() {
        assert_ne!(
            address_key("https://mail.example.com/#inbox"),
            address_key("https://mail.example.com/#sent")
        );
        assert_ne!(
            address_key("https://example.com/?id=1"),
            address_key("https://example.com/?id=2")
        );
    }
}
