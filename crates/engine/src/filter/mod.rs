//! Deciding which requests of a page are worth making, and which elements are worth showing.
//!
//! The rest of the crate only knows [`RequestFilter`]. Compiling lists takes a second or two, so
//! it belongs to a background thread of the caller; the result can be shared with any thread.

mod adblock;
mod attribution;
mod policy;
mod stylesheet;

pub use adblock::{AdblockFilter, FilterCacheError};
pub(crate) use attribution::Attribution;
pub(crate) use policy::Policy;
pub(crate) use stylesheet::hiding;

use std::fmt::Debug;

/// Judges requests on Chromium's network thread: implementations must answer in microseconds.
pub trait RequestFilter: Debug + Send + Sync {
    fn judge(&self, request: &FilterRequest<'_>) -> Judgement;

    /// Elements to hide in the document at `url`.
    fn cosmetics(&self, url: &str) -> Cosmetics;

    /// More elements to hide, given the classes and identifiers present in a document. Only
    /// worth asking when [`Cosmetics::generic`] is set.
    fn selectors_for(&self, classes: &[String], ids: &[String], kept: &[String]) -> Vec<String>;
}

#[derive(Clone, Copy, Debug)]
pub struct FilterRequest<'a> {
    pub url: &'a str,
    /// Address of the page, the one in the address bar.
    pub document: &'a str,
    pub method: &'a str,
    pub kind: ResourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKind {
    Frame,
    Script,
    Stylesheet,
    Image,
    Font,
    Media,
    Object,
    Fetch,
    Ping,
    WebSocket,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judgement {
    Allow,
    Block,
    /// Go on, without the tracking parameters.
    Rewrite(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cosmetics {
    /// CSS selectors of elements to hide.
    pub selectors: Vec<String>,
    /// Selectors the site is exempted from, to be handed back to
    /// [`RequestFilter::selectors_for`].
    pub kept: Vec<String>,
    /// Whether rules that apply to every site apply to this one.
    pub generic: bool,
}
