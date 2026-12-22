//! Every action of the browser.

mod application;
mod page;
mod spaces;
mod tabs;

use super::ActionDefinition;

/// The identifiers, to compare with instead of writing them again.
pub mod ids {
    pub use super::application::ids::*;
    pub use super::page::ids::*;
    pub use super::spaces::GO_TO_SPACE;
    pub use super::spaces::ids::*;
    pub use super::tabs::GO_TO_TAB;
    pub use super::tabs::ids::*;
}

/// Declares actions: `NAME = "id", Category, [macOS shortcuts, Linux shortcuts], "keywords";`.
/// `hidden` after the keywords keeps an action out of the command bar.
macro_rules! actions {
    ($($name:ident = $id:literal, $category:ident, [$macos:literal, $linux:literal],
       $keywords:literal $($hidden:ident)?;)+) => {
        pub(super) mod ids {
            $(pub const $name: &str = $id;)+
        }

        pub(super) const ACTIONS: &[crate::shortcuts::ActionDefinition] = &[$(
            crate::shortcuts::ActionDefinition {
                id: ids::$name,
                category: crate::shortcuts::Category::$category,
                label_key: concat!("action.", $id),
                number: None,
                keywords: $keywords,
                listed: stringify!($($hidden)?).is_empty(),
                macos: $macos,
                linux: $linux,
            },
        )+];
    };
}

/// Declares nine actions, one per digit: "go to tab 1" to "go to tab 9".
macro_rules! numbered_actions {
    ($name:ident = $id:literal, $category:ident, [$macos:literal, $linux:literal],
     $keywords:literal) => {
        numbered_actions!(@each $name, $id, $category, $macos, $linux, $keywords;
            1 2 3 4 5 6 7 8 9);
    };
    (@each $name:ident, $id:literal, $category:ident, $macos:literal, $linux:literal,
     $keywords:literal; $($number:literal)+) => {
        pub const $name: [&str; 9] = [$(concat!($id, "-", $number)),+];

        pub(super) const NUMBERED: &[crate::shortcuts::ActionDefinition] = &[$(
            crate::shortcuts::ActionDefinition {
                id: concat!($id, "-", $number),
                category: crate::shortcuts::Category::$category,
                label_key: concat!("action.", $id),
                number: Some($number),
                keywords: $keywords,
                listed: false,
                macos: concat!($macos, $number),
                linux: concat!($linux, $number),
            },
        )+];
    };
}

use {actions, numbered_actions};

/// All the actions, grouped in the order of the menus.
pub fn catalogue() -> impl Iterator<Item = &'static ActionDefinition> {
    [
        tabs::ACTIONS,
        tabs::NUMBERED,
        spaces::ACTIONS,
        spaces::NUMBERED,
        page::ACTIONS,
        application::ACTIONS,
    ]
    .into_iter()
    .flatten()
}

pub fn action(id: &str) -> Option<&'static ActionDefinition> {
    catalogue().find(|action| action.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::{Platform, Shortcut, reservation};
    use std::collections::{BTreeMap, BTreeSet};

    const PLATFORMS: [Platform; 2] = [Platform::MacOs, Platform::Linux];

    #[test]
    fn identifiers_are_unique_and_tidy() {
        let mut seen = BTreeSet::new();
        for action in catalogue() {
            assert!(seen.insert(action.id), "{} appears twice", action.id);
            let tidy = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
            assert!(action.id.bytes().all(tidy), "{}", action.id);
        }
    }

    #[test]
    fn two_actions_never_share_a_default_shortcut() {
        for platform in PLATFORMS {
            let mut owners: BTreeMap<Shortcut, &str> = BTreeMap::new();
            for action in catalogue() {
                for shortcut in action.default_shortcuts(platform) {
                    let owner = owners.insert(shortcut, action.id);
                    let label = shortcut.label(platform);
                    assert_eq!(owner, None, "{label} also triggers {}", action.id);
                }
            }
        }
    }

    #[test]
    fn default_shortcuts_are_well_formed_and_free_to_use() {
        for platform in PLATFORMS {
            for action in catalogue() {
                let text = action.default_setting(platform);
                let shortcuts = Shortcut::parse_all(text, platform).unwrap();
                for shortcut in shortcuts {
                    assert_eq!(reservation(shortcut, platform), None, "{text}");
                }
            }
        }
    }

    #[test]
    fn only_the_actions_of_a_series_share_a_label() {
        let mut labels = BTreeMap::new();
        for action in catalogue() {
            let numbers: &mut Vec<_> = labels.entry(action.label_key).or_default();
            numbers.push(action.number);
        }
        for (label, numbers) in labels {
            let expected: Vec<Option<u8>> = match numbers.len() {
                1 => vec![None],
                _ => (1..=9).map(Some).collect(),
            };
            assert_eq!(numbers, expected, "{label}");
        }
    }

    #[test]
    fn keywords_are_lower_case_words() {
        for action in catalogue() {
            assert_eq!(action.keywords, action.keywords.to_lowercase());
            assert!(!action.keywords.trim().is_empty(), "{}", action.id);
        }
    }

    #[test]
    fn an_action_is_found_by_its_identifier() {
        assert_eq!(action(ids::NEW_TAB).unwrap().id, "new-tab");
        assert_eq!(action(ids::GO_TO_TAB[2]).unwrap().number, Some(3));
        assert_eq!(action(ids::GO_TO_SPACE[8]).unwrap().number, Some(9));
        assert_eq!(action("nope"), None);
    }

    #[test]
    fn an_action_that_needs_a_key_is_not_listed() {
        assert!(action(ids::NEW_TAB).unwrap().listed);
        assert!(!action(ids::FIND_NEXT).unwrap().listed);
        assert!(!action(ids::GO_TO_TAB[0]).unwrap().listed);
    }
}
