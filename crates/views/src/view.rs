use crate::images::Images;
use crate::look::Look;
use crate::words::Words;
use solstice_application::State;
use solstice_application::state::Window;
use solstice_domain::layout::WindowLayout;
use solstice_domain::time::Timestamp;
use solstice_ui::controls::Tokens;

/// The element of the page of a tab has the key `(SURFACE_KEY, tab.0)`: the shell uses it to send
/// the keyboard there.
pub const SURFACE_KEY: &str = "page";

/// Everything a view reads.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub state: &'a State,
    pub window: &'a Window,
    pub layout: &'a WindowLayout,
    pub look: &'a Look,
    pub words: Words,
    pub images: &'a dyn Images,
    pub now: Timestamp,
    /// Minutes to add to universal time to get the time of the user.
    pub utc_offset_minutes: i32,
}

impl std::fmt::Debug for View<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("window", &self.window.id)
            .finish_non_exhaustive()
    }
}

impl View<'_> {
    pub(crate) const fn tokens(&self) -> &Tokens {
        &self.look.tokens
    }
}
