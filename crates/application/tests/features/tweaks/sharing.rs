//! Tweaks given and received as text.

use super::{hiding, last_message, with_tweaks};
use solstice_application::AskId;
use solstice_application::effect::SystemRequest;
use solstice_application::event::StorageEvent;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::ports::system::ClipboardContent;
use solstice_domain::ids::TweakId;
use solstice_domain::tweaks::{Tweak, export_tweaks};
use solstice_testkit::browser::Browser;

/// Imports what the clipboard holds.
fn import(browser: &mut Browser, clipboard: Option<&str>) {
    browser.take_effects();
    browser.send(TweakCommand::Import);
    let requests = browser.take_system_requests();
    let [SystemRequest::Paste { ask }] = requests[..] else {
        panic!("{requests:?}");
    };
    paste(browser, ask, clipboard);
}

fn paste(browser: &mut Browser, ask: AskId, text: Option<&str>) {
    browser.storage(StorageEvent::TextPasted {
        ask,
        text: text.map(str::to_owned),
    });
}

fn shared() -> String {
    let scripted = Tweak {
        script: "steal()".into(),
        ..hiding(1, "example.com", ".ad")
    };
    export_tweaks(&[scripted])
}

#[test]
fn a_tweak_is_copied_as_text_that_can_be_read_back() {
    let mut browser = with_tweaks(vec![hiding(11, "example.com", ".ad")]);
    browser.take_effects();
    browser.send(TweakCommand::Export(TweakId(11)));
    let requests = browser.take_system_requests();
    let [SystemRequest::Copy(ClipboardContent::Text(text))] = &requests[..] else {
        panic!("{requests:?}");
    };
    assert_eq!(last_message(&browser), Some(&Message::TweakCopied));

    let mut friend = Browser::new();
    import(&mut friend, Some(text));
    friend.send(TweakCommand::AcceptImport {
        with_scripts: false,
    });
    assert_eq!(friend.state().tweaks[0].hidden, [".ad"]);
}

#[test]
fn received_tweaks_wait_for_the_user_and_show_their_script() {
    let mut browser = Browser::new();
    import(&mut browser, Some(&shared()));
    assert!(browser.state().tweaks.is_empty());
    let waiting = browser.state().tweak_import.as_ref().unwrap();
    assert_eq!(waiting.window, browser.window_id());
    assert_eq!(
        waiting.tweaks[0].withheld_script.as_deref(),
        Some("steal()")
    );
}

#[test]
fn a_script_from_someone_only_comes_with_the_agreement_of_the_user() {
    for (with_scripts, script) in [(false, ""), (true, "steal()")] {
        let mut browser = Browser::new();
        import(&mut browser, Some(&shared()));
        browser.send(TweakCommand::AcceptImport { with_scripts });
        assert_eq!(browser.state().tweaks[0].script, script);
        assert_eq!(browser.state().tweak_import, None);
        assert_eq!(last_message(&browser), Some(&Message::TweaksAdded(1)));
    }
}

#[test]
fn received_tweaks_can_be_refused() {
    let mut browser = Browser::new();
    import(&mut browser, Some(&shared()));
    browser.send(TweakCommand::CancelImport);
    assert_eq!(browser.state().tweak_import, None);
    assert!(browser.state().tweaks.is_empty());
}

#[test]
fn a_clipboard_without_a_tweak_is_explained() {
    for (clipboard, problem) in [
        (None, Problem::ClipboardEmpty),
        (Some("  "), Problem::ClipboardEmpty),
        (Some("shopping list"), Problem::NotATweak),
    ] {
        let mut browser = Browser::new();
        import(&mut browser, clipboard);
        assert_eq!(last_message(&browser), Some(&Message::Problem(problem)));
        assert_eq!(browser.state().tweak_import, None);
    }
}
