//! Emoji offered as icons, and the ones people type.

/// Things one does, from work to rest. All of them are pictures by nature: older symbols, like the
/// pencil or the plane, may be drawn as letters by the fonts of the system.
pub(super) const SUGGESTED: [&str; 24] = [
    "\u{1f3e0}",
    "\u{1f4bc}",
    "\u{1f4da}",
    "\u{1f4dd}",
    "\u{1f4bb}",
    "\u{1f52c}",
    "\u{1f3a8}",
    "\u{1f3b5}", //
    "\u{1f3ac}",
    "\u{1f3ae}",
    "\u{1f4f7}",
    "\u{1f6d2}",
    "\u{1f373}",
    "\u{1f375}",
    "\u{1f331}",
    "\u{1f43e}", //
    "\u{1f6b2}",
    "\u{1f3c0}",
    "\u{1f9ed}",
    "\u{1f30a}",
    "\u{1f680}",
    "\u{1f4b6}",
    "\u{1f389}",
    "\u{1f319}",
];

/// The last emoji of a text, whole: a family, a flag or a waving hand is several characters.
pub(super) fn last_emoji(text: &str) -> Option<String> {
    let mut groups: Vec<String> = Vec::new();
    for next in text.chars() {
        match groups.last_mut() {
            Some(group) if continues(group, next) => group.push(next),
            _ => groups.push(next.into()),
        }
    }
    groups.into_iter().rev().find(|group| is_emoji(group))
}

const JOINER: char = '\u{200d}';
const KEYCAP: char = '\u{20e3}';

fn is_flag_half(character: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&character)
}

fn continues(group: &str, next: char) -> bool {
    let modifies = matches!(
        next,
        JOINER | KEYCAP | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}'
            | '\u{e0020}'..='\u{e007f}'
    );
    let mut halves = group.chars();
    let half_a_flag = halves.next().is_some_and(is_flag_half) && halves.next().is_none();
    modifies || group.ends_with(JOINER) || (half_a_flag && is_flag_half(next))
}

fn is_emoji(group: &str) -> bool {
    let first = group.chars().next();
    let pictured = first.is_some_and(|first| {
        matches!(
            first,
            '\u{2190}'..='\u{2bff}'
                | '\u{1f000}'..='\u{1faff}'
                | '\u{203c}'
                | '\u{2049}'
                | '\u{2122}'
                | '\u{2139}'
        )
    });
    pictured || group.ends_with(KEYCAP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn an_emoji_is_taken_whole() {
        let whole = [
            "\u{1f469}\u{200d}\u{1f4bb}",
            "\u{1f1eb}\u{1f1f7}",
            "\u{1f44b}\u{1f3fd}",
            "\u{2708}\u{fe0f}",
            "3\u{fe0f}\u{20e3}",
        ];
        for emoji in whole {
            assert_eq!(last_emoji(emoji).as_deref(), Some(emoji));
            assert_eq!(last_emoji(&format!("a {emoji} b")).as_deref(), Some(emoji));
        }
    }

    #[test]
    fn the_last_one_wins() {
        let flags = "\u{1f1eb}\u{1f1f7}\u{1f1e7}\u{1f1ea}";
        assert_eq!(last_emoji(flags).as_deref(), Some("\u{1f1e7}\u{1f1ea}"));
        assert_eq!(
            last_emoji("\u{1f331}\u{1f319}").as_deref(),
            Some("\u{1f319}")
        );
    }

    #[test]
    fn letters_are_not_pictures() {
        for text in ["", "abc", "42", "\u{65e5}\u{672c}", "\u{e9}", "\u{200d}"] {
            assert_eq!(last_emoji(text), None, "{text:?}");
        }
    }

    #[test]
    fn suggestions_are_emoji_and_all_different() {
        let unique: BTreeSet<_> = SUGGESTED.into_iter().collect();
        assert_eq!(unique.len(), SUGGESTED.len());
        for emoji in SUGGESTED {
            assert_eq!(last_emoji(emoji).as_deref(), Some(emoji));
        }
    }
}
