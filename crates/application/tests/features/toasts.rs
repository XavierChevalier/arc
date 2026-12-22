//! Short messages at the edge of a window.

use solstice_application::event::StorageEvent;
use solstice_application::features::toasts::{Message, Offer, Problem, Toast, ToastCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::storage::{DocumentKey, SaveFailure, StorageError};
use solstice_domain::ids::ToastId;
use solstice_testkit::browser::Browser;

/// A message like any other, with a text of its own.
fn fail(browser: &mut Browser, reason: &str) {
    browser.storage(StorageEvent::NotSaved(SaveFailure {
        key: DocumentKey::Settings,
        error: StorageError::Failed(reason.into()),
    }));
}

fn reasons(browser: &Browser) -> Vec<&str> {
    let toasts = browser.window().toasts.iter();
    toasts
        .filter_map(|toast| match &toast.message {
            Message::Problem(Problem::NotSaved(StorageError::Failed(reason))) => {
                Some(reason.as_str())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_message_said_twice_shows_once() {
    let mut browser = Browser::new();
    for reason in ["one", "two", "one"] {
        fail(&mut browser, reason);
    }
    assert_eq!(reasons(&browser), ["two", "one"]);
}

#[test]
fn the_oldest_message_makes_room() {
    let mut browser = Browser::new();
    for reason in ["one", "two", "three", "four", "five"] {
        fail(&mut browser, reason);
    }
    assert_eq!(reasons(&browser), ["two", "three", "four", "five"]);
}

#[test]
fn a_dismissed_message_leaves_the_others() {
    let mut browser = Browser::new();
    fail(&mut browser, "one");
    fail(&mut browser, "two");
    let first = browser.window().toasts[0].id;
    browser.send(ToastCommand::Dismiss(first));
    assert_eq!(reasons(&browser), ["two"]);
}

#[test]
fn the_button_of_a_message_does_what_it_offers_and_puts_it_away() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    let id = ToastId(77);
    browser.arrange(|state| {
        let offer = Some((Offer::Open, WindowCommand::New.into()));
        let message = Message::TabsArchived(2);
        let toasts = &mut state.windows.get_mut(&window).unwrap().toasts;
        toasts.push(Toast { id, message, offer });
    });
    browser.send(ToastCommand::Act(id));
    let state = browser.state();
    assert_eq!(state.windows.len(), 2);
    assert!(state.windows[&window].toasts.is_empty());
}
