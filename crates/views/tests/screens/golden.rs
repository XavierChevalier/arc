//! Screens compared with reference pictures, in `tests/golden`.

use crate::support::picture;
use solstice_testkit::browser::Browser;
use solstice_testkit::golden::assert_golden;

#[test]
fn a_window_with_a_page() {
    let mut browser = Browser::new();
    browser.open_titled("https://example.com/", "Example");
    assert_golden("screens/page", &picture(browser, 1.0));
}
