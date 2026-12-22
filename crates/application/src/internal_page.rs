//! Pages of the browser itself. They live in ordinary tabs, so they can be pinned, split and
//! found like any other, but the interface draws them: Chromium never sees these addresses.

use solstice_domain::ids::{BoardId, NoteId};
use solstice_domain::web_address::INTERNAL_SCHEME;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    #[default]
    General,
    Appearance,
    Spaces,
    Search,
    Links,
    Shortcuts,
    Privacy,
    Passwords,
    Downloads,
    Import,
    About,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LibrarySection {
    #[default]
    Archive,
    History,
    Downloads,
    Boards,
    Notes,
    Tweaks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InternalPage {
    Welcome,
    Settings(SettingsSection),
    Library(LibrarySection),
    Board(BoardId),
    Note(NoteId),
}

impl SettingsSection {
    pub const ALL: [Self; 11] = [
        Self::General,
        Self::Appearance,
        Self::Spaces,
        Self::Search,
        Self::Links,
        Self::Shortcuts,
        Self::Privacy,
        Self::Passwords,
        Self::Downloads,
        Self::Import,
        Self::About,
    ];

    const fn slug(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Spaces => "spaces",
            Self::Search => "search",
            Self::Links => "links",
            Self::Shortcuts => "shortcuts",
            Self::Privacy => "privacy",
            Self::Passwords => "passwords",
            Self::Downloads => "downloads",
            Self::Import => "import",
            Self::About => "about",
        }
    }
}

impl LibrarySection {
    pub const ALL: [Self; 6] = [
        Self::Archive,
        Self::History,
        Self::Downloads,
        Self::Boards,
        Self::Notes,
        Self::Tweaks,
    ];

    const fn slug(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::History => "history",
            Self::Downloads => "downloads",
            Self::Boards => "boards",
            Self::Notes => "notes",
            Self::Tweaks => "tweaks",
        }
    }
}

impl InternalPage {
    /// The page an address leads to; `None` when the address belongs to the web. An unknown
    /// section leads to the first one, an unknown page nowhere.
    pub fn parse(url: &str) -> Option<Self> {
        let rest = url.strip_prefix(INTERNAL_SCHEME)?.strip_prefix("://")?;
        let mut parts = rest.trim_end_matches('/').splitn(2, '/');
        let (page, detail) = (parts.next()?, parts.next().unwrap_or_default());
        match page {
            "welcome" => Some(Self::Welcome),
            "settings" => Some(Self::Settings(
                section(SettingsSection::ALL, detail, SettingsSection::slug).unwrap_or_default(),
            )),
            "library" => Some(Self::Library(
                section(LibrarySection::ALL, detail, LibrarySection::slug).unwrap_or_default(),
            )),
            "board" => detail.parse().ok().map(|id| Self::Board(BoardId(id))),
            "note" => detail.parse().ok().map(|id| Self::Note(NoteId(id))),
            _ => None,
        }
    }

    pub fn url(self) -> String {
        let path = match self {
            Self::Welcome => "welcome".into(),
            Self::Settings(section) => format!("settings/{}", section.slug()),
            Self::Library(section) => format!("library/{}", section.slug()),
            Self::Board(BoardId(id)) => format!("board/{id}"),
            Self::Note(NoteId(id)) => format!("note/{id}"),
        };
        format!("{INTERNAL_SCHEME}://{path}")
    }

    /// Whether two addresses are the same place seen from another section: one tab is enough.
    pub fn is_same_place(self, other: Self) -> bool {
        match (self, other) {
            (Self::Settings(_), Self::Settings(_)) | (Self::Library(_), Self::Library(_)) => true,
            _ => self == other,
        }
    }

    /// Whether the page is one gesture away and holds nothing of its own, unlike a board.
    pub const fn is_always_at_hand(self) -> bool {
        matches!(self, Self::Welcome | Self::Settings(_) | Self::Library(_))
    }
}

fn section<S: Copy, const N: usize>(
    all: [S; N],
    slug: &str,
    of: fn(S) -> &'static str,
) -> Option<S> {
    all.into_iter().find(|section| of(*section) == slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_page() -> Vec<InternalPage> {
        SettingsSection::ALL
            .map(InternalPage::Settings)
            .into_iter()
            .chain(LibrarySection::ALL.map(InternalPage::Library))
            .chain([
                InternalPage::Welcome,
                InternalPage::Board(BoardId(7)),
                InternalPage::Note(NoteId(8)),
            ])
            .collect()
    }

    #[test]
    fn every_page_is_found_again_from_its_address() {
        for page in every_page() {
            assert_eq!(InternalPage::parse(&page.url()), Some(page));
        }
    }

    #[test]
    fn addresses_of_the_web_are_not_internal() {
        for url in [
            "https://example.com/settings",
            "solstice.example.com",
            "solstice:settings",
            "",
        ] {
            assert_eq!(InternalPage::parse(url), None, "{url}");
        }
    }

    #[test]
    fn an_unknown_section_shows_the_first_one() {
        assert_eq!(
            InternalPage::parse("solstice://settings/teleportation"),
            Some(InternalPage::Settings(SettingsSection::General))
        );
        assert_eq!(InternalPage::parse("solstice://teleportation"), None);
        assert_eq!(InternalPage::parse("solstice://board/seven"), None);
    }

    #[test]
    fn sections_share_one_place_but_boards_do_not() {
        let settings = InternalPage::Settings;
        assert!(settings(SettingsSection::About).is_same_place(settings(SettingsSection::Search)));
        assert!(!InternalPage::Board(BoardId(1)).is_same_place(InternalPage::Board(BoardId(2))));
    }
}
