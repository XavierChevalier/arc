//! What floats comes and goes in a movement, never in one frame.

use super::confirm::about;
use super::mini_player::watching;
use super::toasts::three_messages;
use crate::stage::situations::{ask, on_page, on_window, reading};
use crate::support::screen;
use solstice_application::features::capture::CaptureCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::folders::FeedEditor;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::prompts::{Departure, PageQuestion};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_application::ports::engine::RequestId;
use solstice_application::state::{Overlay, Question};
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::FindState;
use solstice_domain::permissions::PermissionKind;
use solstice_testkit::browser::Browser;

/// Enough for any movement to end, and for a caret to look the same again.
const BLINKS: f64 = 1060.0;

type Change = Box<dyn FnOnce(&mut Browser)>;

/// Something that floats, how it comes and how it goes.
struct Visit {
    name: &'static str,
    browser: Browser,
    open: Change,
    close: Change,
}

impl Visit {
    fn new(
        name: &'static str,
        browser: Browser,
        open: impl FnOnce(&mut Browser) + 'static,
        close: impl FnOnce(&mut Browser) + 'static,
    ) -> Self {
        Self {
            name,
            browser,
            open: Box::new(open),
            close: Box::new(close),
        }
    }

    fn asking(name: &'static str, question: PageQuestion) -> Self {
        let (browser, tab) = reading();
        let open = move |browser: &mut Browser| {
            ask(browser, tab, question);
        };
        let close = |browser: &mut Browser| browser.arrange(|state| state.prompts.clear());
        Self::new(name, browser, open, close)
    }

    fn overlay(name: &'static str, open: impl FnOnce(&mut Browser) + 'static) -> Self {
        let close = |browser: &mut Browser| on_window(browser, |window| window.overlay = None);
        Self::new(name, reading().0, open, close)
    }

    /// The moves for which the scene, some time after them, is or is not the final one.
    fn moves(self, reduced: bool, after: f64, at_rest: bool) -> Vec<String> {
        let mut screen = screen(self.browser);
        screen.ui().set_reduced_motion(reduced);
        screen.settle();
        let mut found = Vec::new();
        for (change, what) in [(self.open, "comes"), (self.close, "goes")] {
            screen.set(change);
            screen.advance(after);
            let then = screen.scene().clone();
            screen.advance(BLINKS);
            if (then == *screen.scene()) == at_rest {
                found.push(format!("{} {what}", self.name));
            }
        }
        found
    }
}

fn questions() -> [Visit; 2] {
    let permission = PageQuestion::Permission {
        request: RequestId(1),
        origin: "https://example.com".into(),
        permissions: vec![PermissionKind::Camera],
    };
    let leaving = PageQuestion::LeavePage {
        request: RequestId(1),
        departure: Departure::Elsewhere,
    };
    [
        Visit::asking("a question that can wait", permission),
        Visit::asking("a question in the way", leaving),
    ]
}

fn visits() -> Vec<Visit> {
    let feed = FeedEditor {
        folder: None,
        url: "https://example.com".into(),
        checking: false,
        found: Vec::new(),
        problem: None,
    };
    let sure = Question::DeleteSpace {
        name: "Garden".into(),
        tabs: 2,
    };
    let find = |tab: TabId, open: bool| {
        move |browser: &mut Browser| {
            on_page(browser, tab, |page| {
                page.find = open.then(FindState::default);
            });
        }
    };
    let (story, tab) = reading();
    let (mut film, player) = watching(true);
    film.send(MiniPlayerCommand::Close);
    let [waiting, in_the_way] = questions();
    vec![
        waiting,
        in_the_way,
        Visit::overlay("the command bar", |browser| {
            browser.send(CommandBarCommand::Open(CommandBarMode::NewTab));
        }),
        Visit::overlay("the panel of the site", |browser| {
            browser.send(SiteCommand::TogglePanel);
        }),
        Visit::overlay("the choice of a picture", |browser| {
            browser.send(CaptureCommand::Start);
        }),
        Visit::overlay("the editor of a feed", |browser| {
            on_window(browser, |window| {
                window.overlay = Some(Overlay::FeedEditor(feed));
            });
        }),
        Visit::overlay("a last warning", |browser| {
            on_window(browser, |window| window.overlay = Some(about(sure)));
        }),
        Visit::overlay("the editor of a space", |browser| {
            let space = browser.window().space;
            browser.send(SpaceCommand::StartEditing(space));
        }),
        Visit::new(
            "the switcher",
            watching(true).0,
            |browser| browser.send(SwitcherCommand::Next),
            |browser| browser.send(SwitcherCommand::Cancel),
        ),
        Visit::new(
            "the search in a page",
            story,
            find(tab, true),
            find(tab, false),
        ),
        Visit::new(
            "the mini player",
            film,
            move |browser| browser.send(MiniPlayerCommand::Show(player)),
            |browser| browser.send(MiniPlayerCommand::Close),
        ),
        Visit::new(
            "a message",
            reading().0,
            |browser| {
                let messages = three_messages().window().toasts.clone();
                on_window(browser, |window| window.toasts = messages);
            },
            |browser| on_window(browser, |window| window.toasts.clear()),
        ),
    ]
}

#[test]
fn nothing_that_floats_comes_or_goes_in_one_frame() {
    let cut = |visit: Visit| visit.moves(false, 8.0, true);
    let cuts: Vec<_> = visits().into_iter().flat_map(cut).collect();
    assert_eq!(cuts, Vec::<String>::new());
}

#[test]
fn with_less_motion_what_floats_only_fades_and_not_for_long() {
    let slow = |visit: Visit| visit.moves(true, 130.0, false);
    let slow: Vec<_> = visits().into_iter().flat_map(slow).collect();
    assert_eq!(slow, Vec::<String>::new());
}
