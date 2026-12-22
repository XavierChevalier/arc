//! The editor of live folders.

use super::*;

fn editor(browser: &Browser) -> &FeedEditor {
    match &browser.window().overlay {
        Some(Overlay::FeedEditor(editor)) => editor,
        other => panic!("the editor is open: {other:?}"),
    }
}

#[test]
fn a_folder_named_after_the_feed_is_created_with_its_entries() {
    let mut browser = Browser::new();
    let (ask, request) = submit(&mut browser, "news.example/feed");
    assert_eq!(request.url, FEED);
    assert_eq!(request.from_page, None);
    assert!(editor(&browser).checking);
    assert_eq!(browser.state().workspace.folders().count(), 0);

    let moved = "https://news.example/rss.xml";
    let body = feed("The News", &["one", "two"]);
    answer(&mut browser, ask, page(moved, body));
    let id = top_folder(&browser);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(folder(&browser, id).name, "The News");
    // The address after redirects saves a detour next time.
    assert_eq!(folder(&browser, id).feed.as_ref().unwrap().url, moved);
    assert_eq!(titles(&browser, id), ["one", "two"]);
    let status = browser.state().feeds[&id];
    assert_eq!(status.refreshed_at, Some(browser.now()));
    assert!(!status.refreshing);
}

#[test]
fn a_feed_without_a_title_is_named_after_its_site() {
    let mut browser = Browser::new();
    let (ask, _) = submit(&mut browser, FEED);
    answer(&mut browser, ask, page(FEED, feed(" ", &["one"])));
    let id = top_folder(&browser);
    assert_eq!(folder(&browser, id).name, "news.example");
}

#[test]
fn only_addresses_of_the_web_are_followed() {
    for typed in [
        "",
        "   ",
        "fresh bread",
        "file:///etc/passwd",
        "solstice://settings",
        "javascript:alert(1)",
    ] {
        let mut browser = Browser::new();
        browser.take_effects();
        browser.send(FolderCommand::EditFeed(None));
        browser.send(FolderCommand::SaveFeed { url: typed.into() });
        assert_eq!(fetches(&mut browser), [], "{typed}");
        let problem = editor(&browser).problem;
        assert_eq!(problem, Some(FeedProblem::NotAnAddress), "{typed}");
        assert!(!editor(&browser).checking);
    }
}

#[test]
fn the_feeds_of_a_web_page_are_proposed_then_followed() {
    let mut browser = Browser::new();
    let (ask, _) = submit(&mut browser, "news.example");
    let html = "<html><head><title>News</title>\
         <link rel=alternate type=application/rss+xml title=All href=/feed>\
         <link rel=alternate type=application/atom+xml title=Sport href=/sport>";
    let home = "https://news.example/";
    answer(&mut browser, ask, page(home, html.into()));
    let expected = [
        ("All".to_owned(), FEED.to_owned()),
        ("Sport".to_owned(), "https://news.example/sport".to_owned()),
    ];
    assert_eq!(editor(&browser).found, expected);
    assert_eq!(editor(&browser).problem, None);
    assert!(!editor(&browser).checking);

    let url = FEED.to_owned();
    browser.send(FolderCommand::SaveFeed { url });
    let (ask, request) = only_fetch(&mut browser);
    assert_eq!(request.url, FEED);
    // Such an address comes from the page, not from the user.
    assert_eq!(request.from_page.as_deref(), Some(home));
    answer(&mut browser, ask, page(FEED, feed("The News", &["one"])));
    let id = top_folder(&browser);
    assert_eq!(folder(&browser, id).name, "The News");
}

#[test]
fn what_went_wrong_is_said_and_the_address_can_be_corrected() {
    let cases = [
        (Err(FetchError::TimedOut), FeedProblem::Unreachable),
        (Err(FetchError::InvalidAddress), FeedProblem::NotAnAddress),
        (page(FEED, b"<html>".to_vec()), FeedProblem::NotAFeed),
    ];
    for (result, problem) in cases {
        let mut browser = Browser::new();
        let (ask, _) = submit(&mut browser, FEED);
        answer(&mut browser, ask, result);
        assert_eq!(editor(&browser).problem, Some(problem));
        assert!(!editor(&browser).checking);
        let corrected = "news.example/rss".to_owned();
        browser.send(FolderCommand::DraftFeed(corrected.clone()));
        assert_eq!(editor(&browser).problem, None);
        assert_eq!(editor(&browser).url, corrected);
    }
}

#[test]
fn typing_or_closing_abandons_the_check_on_its_way() {
    use solstice_application::effect::SystemRequest;
    let typing = FolderCommand::DraftFeed("news.example/other".into());
    for command in [typing, FolderCommand::CancelFeed] {
        let mut browser = Browser::new();
        let (ask, _) = submit(&mut browser, FEED);
        browser.send(command);
        let requests = browser.take_system_requests();
        assert!(requests.contains(&SystemRequest::CancelFetch(ask)));
        answer(&mut browser, ask, page(FEED, feed("The News", &["one"])));
        assert_eq!(browser.state().workspace.folders().count(), 0);
    }
}

#[test]
fn an_existing_folder_becomes_live_and_keeps_its_name_and_tabs() {
    let mut browser = Browser::new();
    let (id, _) = folder_of(&mut browser, 1);
    browser.send(FolderCommand::EditFeed(Some(id)));
    assert_eq!(editor(&browser).folder, Some(id));
    browser.take_effects();
    browser.send(FolderCommand::SaveFeed { url: FEED.into() });
    let (ask, _) = only_fetch(&mut browser);
    answer(&mut browser, ask, page(FEED, feed("The News", &["one"])));
    assert_eq!(browser.state().workspace.folders().count(), 1);
    assert_eq!(folder(&browser, id).name, "New folder");
    assert_eq!(folder(&browser, id).children.len(), 2);
}

#[test]
fn the_editor_shows_the_address_a_folder_follows() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    browser.send(FolderCommand::EditFeed(Some(id)));
    assert_eq!(editor(&browser).url, FEED);
    browser.send(FolderCommand::CancelFeed);
    browser.send(FolderCommand::EditFeed(Some(FolderId(999))));
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_private_window_follows_nothing() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    browser.send(CommandBarCommand::Close);
    browser.send(FolderCommand::EditFeed(None));
    assert_eq!(browser.window().overlay, None);
}
