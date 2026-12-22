use crate::fingerprint::Fingerprint;
use std::borrow::Cow;
use std::fmt;

/// The name of an element among its siblings.
///
/// Give one to every element whose siblings may come, go or move: rows, tabs, panels. The state
/// kept for an element (focus, hover, animations) follows its key, combined with those of its
/// ancestors. Elements without a key are known by their position among the other siblings
/// without a key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ElementKey {
    name: Cow<'static, str>,
    detail: Detail,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Detail {
    None,
    Number(u64),
    Text(String),
}

impl ElementKey {
    fn new(name: impl Into<Cow<'static, str>>, detail: Detail) -> Self {
        Self {
            name: name.into(),
            detail,
        }
    }
}

impl From<&'static str> for ElementKey {
    fn from(name: &'static str) -> Self {
        Self::new(name, Detail::None)
    }
}

impl From<String> for ElementKey {
    fn from(name: String) -> Self {
        Self::new(name, Detail::None)
    }
}

impl From<u64> for ElementKey {
    fn from(number: u64) -> Self {
        Self::new("", Detail::Number(number))
    }
}

/// A family of rows and the identifier of one of them: `("tab", id)`.
impl From<(&'static str, u64)> for ElementKey {
    fn from((name, number): (&'static str, u64)) -> Self {
        Self::new(name, Detail::Number(number))
    }
}

impl From<(&'static str, String)> for ElementKey {
    fn from((name, text): (&'static str, String)) -> Self {
        Self::new(name, Detail::Text(text))
    }
}

impl fmt::Display for ElementKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        match &self.detail {
            Detail::None => Ok(()),
            Detail::Number(number) => write!(f, ":{number}"),
            Detail::Text(text) => write!(f, ":{text}"),
        }
    }
}

/// The identity of an element from one frame to the next, and in the accessibility tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(pub u64);

impl ElementId {
    /// The invisible parent of the view.
    pub const ROOT: Self = Self(1);

    pub(crate) fn keyed(parent: Self, key: &ElementKey) -> Self {
        Self(Fingerprint::of(&(parent.0, key)))
    }

    pub(crate) fn positional(parent: Self, position: u32) -> Self {
        Self(Fingerprint::of(&(parent.0, position)))
    }

    /// Another identity for an element whose key is already taken.
    pub(crate) fn disambiguated(self) -> Self {
        Self(Fingerprint::of(&(self.0, "duplicate")))
    }
}
