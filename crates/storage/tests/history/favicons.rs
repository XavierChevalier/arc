use super::*;

#[test]
fn an_icon_is_served_until_it_expires() {
    let mut history = history();
    let url = "https://a.test/icon";
    history.store_favicon(url, b"old", NOW).unwrap();
    history.store_favicon(url, b"png", NOW.plus(DAY)).unwrap();
    assert_eq!(history.favicon(url, NOW).unwrap(), Some(b"png".to_vec()));
    assert_eq!(history.favicon(url, NOW.plus(DAY)).unwrap(), None);
    assert_eq!(history.favicon("https://b.test/icon", NOW).unwrap(), None);
}

#[test]
fn expired_icons_are_removed_for_good() {
    let mut history = history();
    history.store_favicon("short", b"1", NOW).unwrap();
    history.store_favicon("long", b"2", NOW.plus(DAY)).unwrap();
    history.remove_expired_favicons(NOW).unwrap();
    // Going back in time shows that the first one is gone, not merely hidden.
    let before = NOW.plus(-DAY);
    assert_eq!(history.favicon("short", before).unwrap(), None);
    assert!(history.favicon("long", before).unwrap().is_some());
}
