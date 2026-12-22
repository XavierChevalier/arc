//! The right to come to the front.
//!
//! Systems keep windows from jumping in front of what the user is doing. A window may only do it
//! when the user has just asked for it elsewhere, by a click on a link or on a notification: Linux
//! desktops then give a token to whoever answers the click, who gives it back with the window.

use std::sync::{Arc, Mutex, PoisonError};

/// The last token received, until a window uses it. Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Invitation(Arc<Mutex<Option<String>>>);

impl Invitation {
    pub(crate) fn leave(&self, token: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(token);
    }

    /// A token only works once.
    pub fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The token of whoever launched us, which none of our own processes must find after us. To call
/// before there are any threads: they could be reading the environment.
#[cfg(target_os = "linux")]
pub fn invitation_of_the_launch() -> Option<String> {
    let read = |name| std::env::var(name).ok();
    let token = chosen(read("XDG_ACTIVATION_TOKEN"), read("DESKTOP_STARTUP_ID"));
    winit::platform::startup_notify::reset_activation_token_env();
    token
}

/// Elsewhere the system knows by itself who was clicked.
#[cfg(not(target_os = "linux"))]
pub const fn invitation_of_the_launch() -> Option<String> {
    None
}

/// Wayland has its own, and X11 the one that came first. Desktops of Wayland may give both.
#[cfg(any(target_os = "linux", test))]
fn chosen(wayland: Option<String>, x11: Option<String>) -> Option<String> {
    let given = [wayland, x11].into_iter().flatten();
    // One per line is what goes from one launch to another.
    given
        .into_iter()
        .find(|token| !token.is_empty() && !token.contains(char::is_control))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_used_once() {
        let invitation = Invitation::default();
        invitation.clone().leave("click".into());
        assert_eq!(invitation.take(), Some("click".into()));
        assert_eq!(invitation.take(), None);
    }

    #[test]
    fn the_token_of_wayland_comes_before_the_one_of_x11() {
        let some = |token: &str| Some(token.to_owned());
        assert_eq!(chosen(some("wayland"), some("x11")), some("wayland"));
        assert_eq!(chosen(None, some("x11")), some("x11"));
        assert_eq!(chosen(some(""), some("x11")), some("x11"));
        assert_eq!(chosen(some("two\nlines"), None), None);
        assert_eq!(chosen(None, None), None);
    }
}
