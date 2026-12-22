//! What a window manager does to the browser, on the same display.

use std::error::Error;
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, InputFocus, PropMode, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(crate) struct Neighbour {
    connection: RustConnection,
    root: Window,
}

impl Neighbour {
    pub(crate) fn on(display: &str) -> Result<Self> {
        let (connection, screen) = RustConnection::connect(Some(display))?;
        let root = connection.setup().roots[screen].root;
        Ok(Self { connection, root })
    }

    /// The window of the browser, once it is there.
    pub(crate) fn window(&self) -> Result<Option<Window>> {
        let windows = self.connection.query_tree(self.root)?.reply()?.children;
        for window in windows {
            let question = self.connection.get_property(
                false,
                window,
                AtomEnum::WM_CLASS,
                AtomEnum::STRING,
                0,
                64,
            )?;
            // Windows may leave while we look at them.
            let class = question
                .reply()
                .map(|class| class.value)
                .unwrap_or_default();
            if class
                .split(|byte| *byte == 0)
                .any(|name| name == b"solstice")
            {
                return Ok(Some(window));
            }
        }
        Ok(None)
    }

    pub(crate) fn give_keyboard_to(&self, window: Window) -> Result<()> {
        self.connection
            .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)?
            .check()?;
        Ok(())
    }

    /// As the window managers of GNOME and Cinnamon do it: the window is said to be hidden, and
    /// stays where it is for the display.
    pub(crate) fn minimize(&self, window: Window) -> Result<()> {
        self.set_states(window, &[self.atom("_NET_WM_STATE_HIDDEN")?])?;
        self.give_keyboard_to(self.root)
    }

    pub(crate) fn restore(&self, window: Window) -> Result<()> {
        self.set_states(window, &[])?;
        self.give_keyboard_to(window)
    }

    fn set_states(&self, window: Window, states: &[Atom]) -> Result<()> {
        let property = self.atom("_NET_WM_STATE")?;
        self.connection
            .change_property32(PropMode::REPLACE, window, property, AtomEnum::ATOM, states)?
            .check()?;
        Ok(())
    }

    fn atom(&self, name: &str) -> Result<Atom> {
        let question = self.connection.intern_atom(false, name.as_bytes())?;
        Ok(question.reply()?.atom)
    }
}
