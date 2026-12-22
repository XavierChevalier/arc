//! What every window has, whatever is open in it.

use crate::support::screen;
use solstice_domain::geometry::Rect;
use solstice_testkit::browser::Browser;

#[test]
fn the_page_of_the_active_tab_fills_the_card() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let card = browser.state().layout(browser.window()).card;
    let screen = screen(browser);
    let surfaces = &screen.frame().surfaces;
    assert_eq!(surfaces.len(), 1);
    assert_eq!(surfaces[0].surface, tab.0);
    let rect = surfaces[0].rect;
    let shown = Rect::new(rect.x, rect.y, rect.width, rect.height);
    assert_eq!(shown, card);
}
