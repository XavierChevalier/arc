//! Pages: opening them, waiting for them, looking at them, touching them.
//!
//! Pages of the scenarios speak through their title: it is all that comes out of a page without
//! asking the engine for more than a person would get.

use crate::elements::{Query, role, sidebar, tab};
use crate::session::Session;
use solstice_application::state::LivePage;
use solstice_domain::geometry::Rect;
use solstice_ui::accesskit::Role;
use solstice_ui::input::{Key, Modifiers, PointerButton};

pub(crate) type Color = [u8; 3];

/// The colour of icons: nothing else in the browser has it.
pub(crate) const MAGENTA: Color = [255, 0, 255];

/// A page of a single colour, so that it can be recognised by its pixels.
pub(crate) fn sheet(title: &str, color: Color) -> String {
    paper(title, color, "")
}

/// A page of a single colour with something in it.
pub(crate) fn paper(title: &str, [red, green, blue]: Color, body: &str) -> String {
    format!(
        "<!doctype html><meta charset=utf-8><title>{title}</title>
        <style>html {{ background: rgb({red} {green} {blue}); height: 100% }}
        body {{ margin: 0; height: 100% }}
        .all {{ display: block; position: fixed; inset: 0 }}</style>{body}"
    )
}

/// The page on screen in the front window.
pub(crate) fn page() -> Query {
    role(Role::WebView)
}

impl Session {
    /// Types an address in the command bar, as in a new tab.
    pub(crate) fn open(&mut self, address: &str) {
        self.press(Modifiers::CONTROL, 't');
        self.find(role(Role::Dialog).named("Command bar"));
        self.type_text(address);
        self.press_key(Key::Enter);
        self.wait_until_gone(role(Role::Dialog).named("Command bar"));
    }

    /// Opens a page of the server and waits until it is there, with this title.
    pub(crate) fn visit(&mut self, path: &str, title: &str) {
        let address = self.server.url(path);
        self.open(&address);
        self.wait_for_page(title);
    }

    /// Waits until the page with this title is on screen, loaded.
    pub(crate) fn wait_for_page(&mut self, title: &str) {
        self.wait(&format!("the page {title:?}"), |session| {
            let live = session.live_page()?;
            let is_there = live.title == title && !live.page.loading;
            (is_there && session.exists(page())).then_some(())
        });
    }

    /// What the browser knows about the page on screen.
    pub(crate) fn live_page(&self) -> Option<&LivePage> {
        let state = self.state();
        state.page(state.active_tab(self.window())?)
    }

    /// Clicks somewhere on the page, from its top left corner.
    pub(crate) fn click_page(&mut self, x: f32, y: f32) {
        self.click_page_with(x, y, PointerButton::Primary);
    }

    pub(crate) fn click_page_with(&mut self, x: f32, y: f32, button: PointerButton) {
        let Rect {
            x: left, y: top, ..
        } = self.find(page()).bounds;
        self.point_at(left + x, top + y);
        self.press_button(button);
    }

    /// The colour of the window at a point, in logical pixels.
    pub(crate) fn color_at(&self, x: f32, y: f32) -> Color {
        let frame = self.frame();
        let picture = frame.picture.as_ref().expect("a window drawn");
        let [column, row] = [x, y].map(|side| (side * frame.scale) as usize);
        let start = (row * picture.width as usize + column) * 4;
        [0, 1, 2].map(|channel| picture.data[start + channel])
    }

    /// Waits until the page on screen shows this colour a little everywhere.
    pub(crate) fn wait_for_color(&mut self, color: Color) {
        self.wait(&format!("a page of colour {color:?}"), |session| {
            let elements = session.elements();
            let all = elements.all(&page());
            let area = all.first()?.bounds;
            let is_there = [0.1, 0.5, 0.9].into_iter().all(|part| {
                let (x, y) = (area.x + area.width * part, area.y + area.height * part);
                is_close(session.color_at(x, y), color)
            });
            is_there.then_some(())
        });
    }

    /// Whether a colour is visible somewhere in an area of the window.
    pub(crate) fn shows_color(&self, area: Rect, color: Color) -> bool {
        let columns = area.x as usize..(area.x + area.width) as usize;
        let mut rows = area.y as usize..(area.y + area.height) as usize;
        rows.any(|y| {
            let mut columns = columns.clone();
            columns.any(|x| is_close(self.color_at(x as f32, y as f32), color))
        })
    }

    /// Waits for the icon of a site in the row of its tab.
    pub(crate) fn wait_for_icon(&mut self, title: &str) {
        let row = self.find(tab(title)).bounds;
        self.wait("an icon in the sidebar", |session| {
            session.shows_color(row, MAGENTA).then_some(())
        });
    }

    /// The address shown in the sidebar.
    pub(crate) fn shown_address(&self) -> String {
        let elements = self.elements();
        let query = role(Role::Button).containing("Address: ").within(sidebar());
        let address = elements.all(&query);
        let address = address.first().map(|element| element.name.as_str());
        address
            .unwrap_or_default()
            .trim_start_matches("Address: ")
            .to_owned()
    }
}

/// Chromium and the graphics card may round differently.
pub(crate) fn is_close(a: Color, b: Color) -> bool {
    a.into_iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}
