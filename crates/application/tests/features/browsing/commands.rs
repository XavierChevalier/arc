//! What the user asks a page to do.

use super::{PAGE, engine_requests};
use solstice_application::effect::{FileRequest, SystemRequest};
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::ports::engine::{EditCommand, EngineEvent, EngineRequest};
use solstice_application::ports::system::{AskId, ClipboardContent, FileDialogKind, SystemEvent};
use solstice_application::{Command, Effect};
use solstice_domain::geometry::Point;
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::Browser;

fn send(browser: &mut Browser, tab: TabId, command: PageCommand) {
    browser.send(Command::Page(tab, command));
}

/// A browser with one page, and nothing left to look at in its effects.
fn with_page() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    browser.take_effects();
    (browser, tab)
}

#[test]
fn orders_go_to_the_engine() {
    let (mut browser, tab) = with_page();
    let ignore_cache = true;
    let place = Point::new(30.0, 40.0);
    let cases = [
        (PageCommand::Back, EngineRequest::Back { tab }),
        (PageCommand::Forward, EngineRequest::Forward { tab }),
        (
            PageCommand::Reload { ignore_cache },
            EngineRequest::Reload { tab, ignore_cache },
        ),
        (PageCommand::Stop, EngineRequest::Stop { tab }),
        (PageCommand::Print, EngineRequest::Print { tab }),
        (PageCommand::ViewSource, EngineRequest::ViewSource { tab }),
        (
            PageCommand::ToggleDevTools,
            EngineRequest::ToggleDevTools { tab },
        ),
        (
            PageCommand::Inspect(place),
            EngineRequest::Inspect {
                tab,
                position: place,
            },
        ),
        (
            PageCommand::TogglePlayback,
            EngineRequest::TogglePlayback { tab },
        ),
        (
            PageCommand::ExitFullscreen,
            EngineRequest::ExitFullscreen { tab },
        ),
        (
            PageCommand::Edit(EditCommand::Copy),
            EngineRequest::Edit {
                tab,
                command: EditCommand::Copy,
            },
        ),
        (
            PageCommand::ReplaceMisspelled("sun".into()),
            EngineRequest::ReplaceMisspelled {
                tab,
                word: "sun".into(),
            },
        ),
    ];
    for (command, request) in cases {
        send(&mut browser, tab, command);
        assert_eq!(engine_requests(&mut browser), [request]);
    }
}

#[test]
fn orders_to_a_tab_without_a_page_are_ignored() {
    let (mut browser, tab) = with_page();
    browser.open("https://example.org/");
    browser.send(TabCommand::Unload(tab));
    browser.take_effects();
    let ignore_cache = false;
    for command in [
        PageCommand::Back,
        PageCommand::Print,
        PageCommand::Reload { ignore_cache },
    ] {
        send(&mut browser, tab, command);
    }
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn a_page_keeps_its_address_until_the_next_one_arrives() {
    let (mut browser, tab) = with_page();
    send(
        &mut browser,
        tab,
        PageCommand::Navigate("https://slow.example/".into()),
    );
    let page = &browser.state().page(tab).unwrap().page;
    assert_eq!((page.url.as_str(), page.loading), (PAGE, true));
}

#[test]
fn a_dangerous_address_does_not_reach_the_page() {
    let (mut browser, tab) = with_page();
    send(
        &mut browser,
        tab,
        PageCommand::Navigate("javascript:alert(1)".into()),
    );
    assert_eq!(engine_requests(&mut browser), []);
    let refused = Message::Problem(Problem::AddressRefused);
    assert_eq!(browser.window().toasts[0].message, refused);
}

#[test]
fn an_address_typed_over_a_page_of_the_browser_opens_beside_it() {
    let mut browser = Browser::new();
    let url = InternalPage::Settings(SettingsSection::General).url();
    browser.send(TabCommand::Open {
        url,
        disposition: Disposition::NewTab,
    });
    let settings = browser.active_tab().unwrap();
    send(&mut browser, settings, PageCommand::Navigate(PAGE.into()));
    let shown = browser.active_tab().unwrap();
    assert_ne!(shown, settings);
    assert_eq!(browser.engine().page(shown).unwrap().url, PAGE);
}

#[test]
fn zoom_goes_by_steps_and_back_to_normal() {
    let (mut browser, tab) = with_page();
    let zoom = |browser: &Browser| browser.engine().page(tab).unwrap().zoom;
    send(&mut browser, tab, PageCommand::ZoomIn);
    assert!(zoom(&browser) > 1.0);
    send(&mut browser, tab, PageCommand::ZoomOut);
    send(&mut browser, tab, PageCommand::ZoomOut);
    assert!(zoom(&browser) < 1.0);
    send(&mut browser, tab, PageCommand::ResetZoom);
    assert!((zoom(&browser) - 1.0).abs() < f64::EPSILON);
}

#[test]
fn a_tab_is_silenced_and_heard_again() {
    let (mut browser, tab) = with_page();
    send(&mut browser, tab, PageCommand::ToggleMute);
    assert!(browser.engine().page(tab).unwrap().muted);
    send(&mut browser, tab, PageCommand::ToggleMute);
    assert!(!browser.engine().page(tab).unwrap().muted);
}

#[test]
fn a_selection_is_searched_in_a_new_tab() {
    let (mut browser, tab) = with_page();
    send(
        &mut browser,
        tab,
        PageCommand::SearchSelection(" polar night ".into()),
    );
    let shown = browser.active_tab().unwrap();
    assert_ne!(shown, tab);
    let engine = browser.state().settings.default_engine().unwrap();
    let expected = engine.search_address("polar night");
    assert_eq!(browser.engine().page(shown).unwrap().url, expected);
}

#[test]
fn an_image_written_in_its_address_can_be_saved_but_not_a_script() {
    let (mut browser, tab) = with_page();
    let url = String::from("data:image/png;base64,AAAA");
    send(&mut browser, tab, PageCommand::Download(url.clone()));
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::Download { tab, url }]
    );
    send(
        &mut browser,
        tab,
        PageCommand::Download("javascript:alert(1)".into()),
    );
    assert_eq!(engine_requests(&mut browser), []);
    let refused = Message::Problem(Problem::AddressRefused);
    assert_eq!(browser.window().toasts[0].message, refused);
}

#[test]
fn text_of_a_menu_is_copied() {
    let (mut browser, tab) = with_page();
    send(&mut browser, tab, PageCommand::CopyText("sun".into()));
    let copy = SystemRequest::Copy(ClipboardContent::Text("sun".into()));
    assert_eq!(browser.take_system_requests(), [copy]);
    assert_eq!(browser.window().toasts[0].message, Message::TextCopied);
}

/// Asks to save the page, and returns the name suggested to the user.
fn ask_for_pdf(browser: &mut Browser, tab: TabId) -> (AskId, String) {
    send(browser, tab, PageCommand::SavePdf);
    match browser.take_system_requests().remove(0) {
        SystemRequest::ShowDialog { ask, dialog } => match dialog.kind {
            FileDialogKind::Save { file_name } => (ask, file_name),
            other => panic!("not a place to save: {other:?}"),
        },
        other => panic!("no dialog: {other:?}"),
    }
}

#[test]
fn a_page_is_saved_as_a_document_where_the_user_wants() {
    let (mut browser, tab) = with_page();
    let (ask, file_name) = ask_for_pdf(&mut browser, tab);
    assert_eq!(file_name, "Example.pdf");
    let path = std::path::PathBuf::from("/home/ada/Example.pdf");
    let paths = vec![path.clone()];
    browser.system(SystemEvent::FilesChosen { ask, paths });
    let save = EngineRequest::SavePdf {
        tab,
        path: path.clone(),
    };
    assert_eq!(engine_requests(&mut browser), [save]);
    let succeeded = true;
    browser.report(EngineEvent::PdfSaved {
        tab,
        path: path.clone(),
        succeeded,
    });
    assert_eq!(
        browser.window().toasts[0].message,
        Message::PdfSaved { path }
    );
}

#[test]
fn a_document_nobody_wants_to_place_is_not_saved() {
    let (mut browser, tab) = with_page();
    let (ask, _) = ask_for_pdf(&mut browser, tab);
    browser.system(SystemEvent::FilesChosen { ask, paths: vec![] });
    assert_eq!(engine_requests(&mut browser), []);
}

#[test]
fn a_document_that_could_not_be_written_is_a_problem() {
    let (mut browser, tab) = with_page();
    let (path, succeeded) = ("/home/ada/Example.pdf".into(), false);
    browser.report(EngineEvent::PdfSaved {
        tab,
        path,
        succeeded,
    });
    let failed = Message::Problem(Problem::PdfFailed);
    assert_eq!(browser.window().toasts[0].message, failed);
}

#[test]
fn a_page_prints_even_if_the_user_looks_elsewhere_meanwhile() {
    let (mut browser, tab) = with_page();
    send(&mut browser, tab, PageCommand::Print);
    browser.open("https://example.org/");
    browser.take_effects();
    let path = std::path::PathBuf::from("/tmp/page.pdf");
    browser.report(EngineEvent::PrintReady {
        tab,
        path: path.clone(),
    });
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::PrintFile(path)]
    );
}

#[test]
fn a_page_in_the_background_cannot_print_by_itself() {
    let (mut browser, tab) = with_page();
    browser.open("https://example.org/");
    browser.take_effects();
    let path = std::path::PathBuf::from("/tmp/page.pdf");
    browser.report(EngineEvent::PrintReady {
        tab,
        path: path.clone(),
    });
    let delete = Effect::File(FileRequest::Delete(path));
    assert_eq!(browser.take_effects(), [delete]);
}

#[test]
fn an_address_of_the_browser_typed_over_a_page_shows_that_page() {
    let (mut browser, tab) = with_page();
    let settings = InternalPage::Settings(SettingsSection::Privacy);
    send(&mut browser, tab, PageCommand::Navigate(settings.url()));
    let shown = browser.active_tab().unwrap();
    assert_eq!(browser.state().internal_page(shown), Some(settings));
}
