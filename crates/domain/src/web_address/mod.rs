//! Everything the browser needs to know about an address without loading it.
//!
//! Addresses travel as strings: they come from Chromium, from files and from the keyboard, and
//! most of them are only compared or shown. Every function here accepts any string and answers
//! something sensible for one that is not an address.

mod clean;
mod display;
mod homograph;
mod host;
mod known_names;
mod markdown;
mod schemes;
mod security;
mod site;
mod typed;

pub use clean::without_tracking;
pub use display::{address_for_editing, brief_address, display_address, display_host};
pub use host::{host_of, is_local_host, without_www};
pub use markdown::markdown_link;
pub use schemes::{Frame, INTERNAL_SCHEME, NavigationVerdict, navigation_verdict};
pub use security::connection_security;
pub use site::{origin_of, same_site, site_of, site_of_host};
pub use typed::{TypedInput, TypingContext, classify};
