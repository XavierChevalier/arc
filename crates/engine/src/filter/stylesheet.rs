use std::fmt::Write;

/// Rules that hide what `selectors` match. Each selector gets its own rule, because Chromium
/// drops a whole rule when one of its selectors is not understood.
pub(crate) fn hiding<S: AsRef<str>>(selectors: impl IntoIterator<Item = S>) -> String {
    let mut sheet = String::new();
    for selector in selectors {
        let selector = selector.as_ref();
        // A list must not be able to add declarations of its own.
        if !selector.is_empty()
            && !selector.contains(['{', '}', '@', '\\', '\n'])
            && !selector.contains("/*")
        {
            let _ = writeln!(sheet, "{selector}{{display:none!important}}");
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn each_selector_gets_its_own_rule() {
        assert_eq!(
            hiding([".a", "#b > i"]),
            ".a{display:none!important}\n#b > i{display:none!important}\n"
        );
    }

    #[test]
    fn a_selector_cannot_smuggle_declarations() {
        assert_eq!(
            hiding(["a{background:url(//x)}b", "@import 'x'", "a/*", ""]),
            ""
        );
    }

    proptest! {
        #[test]
        fn braces_are_only_ours(selector in ".*") {
            let sheet = hiding([&selector]);
            let blocks = (sheet.matches('{').count(), sheet.matches('}').count());
            prop_assert!(blocks == (0, 0) || blocks == (1, 1));
        }
    }
}
