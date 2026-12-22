//! Short messages at the foot of the card.

use crate::stage::situations::{in_french, on_window, reading};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Offer, Problem, Toast, ToastCommand};
use solstice_application::ports::storage::StorageError;
use solstice_domain::ids::ToastId;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, button, key};

const ID: ToastId = ToastId(8_000);

fn telling_in(message: Message, offer: Option<(Offer, Command)>, french: bool) -> Screen {
    let (mut browser, _) = reading();
    if french {
        browser.arrange(in_french);
    }
    tell(&mut browser, ID, message, offer);
    screen(browser)
}

fn tell(browser: &mut Browser, id: ToastId, message: Message, offer: Option<(Offer, Command)>) {
    let toast = Toast { id, message, offer };
    on_window(browser, |window| window.toasts.push(toast));
}

/// Good news, an offer and a problem.
pub(crate) fn three_messages() -> Browser {
    let (mut browser, _) = reading();
    let undo = Some((Offer::Undo, TabCommand::ReopenClosed.into()));
    tell(&mut browser, ID, Message::AddressCopied, None);
    let id = |rank| ToastId(ID.0 + rank);
    tell(&mut browser, id(1), Message::TabsArchived(4), undo);
    let problem = Message::Problem(Problem::VaultLocked);
    tell(&mut browser, id(2), problem, None);
    browser
}

fn telling(message: Message) -> Screen {
    telling_in(message, None, false)
}

fn toast(id: ToastId) -> Query {
    key(("toast", id.0))
}

fn every_message() -> Vec<Message> {
    let file_name = || "lisbon.pdf".to_owned();
    let path = || "/home/ada/Documents/lisbon.pdf".into();
    let mut messages = vec![
        Message::AddressCopied,
        Message::MarkdownCopied,
        Message::TextCopied,
        Message::PasswordCopied,
        Message::PasswordSaved,
        Message::TabsArchived(1),
        Message::TabsArchived(7),
        Message::TabsSorted,
        Message::LinkOpenedIn {
            space: "Garden".into(),
        },
        Message::DownloadStarted {
            file_name: file_name(),
        },
        Message::DownloadFinished {
            file_name: file_name(),
        },
        Message::DownloadFailed {
            file_name: file_name(),
        },
        Message::PictureCopied,
        Message::PictureSaved { path: path() },
        Message::PictureAdded {
            board: "Kitchen".into(),
        },
        Message::PdfSaved { path: path() },
        Message::TweakCopied,
        Message::TweaksAdded(1),
        Message::TweaksAdded(3),
        Message::BookmarksImported { tabs: 1 },
        Message::BookmarksImported { tabs: 40 },
        Message::BookmarksExported { path: path() },
        Message::PopupBlocked {
            host: "ads.example".into(),
        },
        Message::PageCoversWindow {
            host: Some("video.example".into()),
        },
        Message::PageCoversWindow { host: None },
        Message::DataCleared,
        Message::DefaultBrowser,
    ];
    let problems = [
        Problem::FavoritesFull,
        Problem::FolderTooDeep,
        Problem::SplitFull,
        Problem::LastSpace,
        Problem::ProfileInUse,
        Problem::BlankName,
        Problem::AddressRefused,
        Problem::ClipboardEmpty,
        Problem::NotATweak,
        Problem::ImageUnreadable,
        Problem::CaptureFailed,
        Problem::NothingToCapture,
        Problem::PdfFailed,
        Problem::VaultLocked,
        Problem::NoKeychain,
        Problem::VaultKeyLost,
        Problem::PasswordAltered,
        Problem::VaultOnDisk(StorageError::DiskFull),
        Problem::NotSaved(StorageError::DiskFull),
        Problem::Recovered,
        Problem::NotDefaultBrowser,
        Problem::StartedOver,
        Problem::HistoryNotKept(StorageError::DiskFull),
        Problem::HistoryUnchanged(StorageError::DiskFull),
        Problem::System("no printer".into()),
    ];
    messages.extend(problems.map(Message::Problem));
    messages
}

/// Longer than anyone takes to read, decide and reach the button.
const LONG: f64 = 20_000.0;

#[test]
fn everything_that_happens_is_told_in_both_languages() {
    for message in every_message() {
        let [english, french] = [false, true].map(|french| {
            let screen = telling_in(message.clone(), None, french);
            screen.find(toast(ID)).name
        });
        assert!(!english.is_empty(), "{message:?}");
        assert_ne!(english, french, "{message:?}");
    }
}

#[test]
fn why_the_disk_refused_is_told_in_the_language_of_the_user() {
    let file = || "settings.json".to_owned();
    for error in [
        StorageError::Damaged(file()),
        StorageError::TooRecent(file()),
        StorageError::AccessDenied(file()),
        StorageError::DiskFull,
    ] {
        let message = Message::Problem(Problem::NotSaved(error.clone()));
        let reason_in = |french| {
            let screen = telling_in(message.clone(), None, french);
            let told = screen.find(toast(ID)).name;
            told.split_once(": ").unwrap().1.to_owned()
        };
        assert_ne!(reason_in(false), reason_in(true), "{error}");
        let names_the_file = error != StorageError::DiskFull;
        assert_eq!(reason_in(true).contains(&file()), names_the_file);
    }
}

#[test]
fn what_went_wrong_interrupts_a_screen_reader_and_good_news_wait() {
    let role_of = |message| telling(message).find(toast(ID)).role;
    assert_eq!(role_of(Message::AddressCopied), Some(Role::Status));
    let problem = Message::Problem(Problem::SplitFull);
    assert_eq!(role_of(problem), Some(Role::Alert));
}

#[test]
fn a_file_is_called_by_its_name_and_not_by_its_folder() {
    let path = "/home/ada/Pictures/tram.png".into();
    let screen = telling(Message::PictureSaved { path });
    assert_eq!(screen.find(toast(ID)).name, "Picture saved: tram.png");
}

#[test]
fn a_name_chosen_by_a_site_cannot_hide_its_real_ending() {
    let file_name = "invoice\u{202e}fdp.exe".into();
    let screen = telling(Message::DownloadFinished { file_name });
    assert_eq!(screen.find(toast(ID)).name, "invoicefdp.exe is here");
}

#[test]
fn the_button_does_what_it_offers() {
    let offers = [
        (Offer::Undo, "Undo"),
        (Offer::Show, "Show"),
        (Offer::Open, "Open"),
        (Offer::Retry, "Try again"),
    ];
    for (offer, name) in offers {
        let undo = Some((offer, TabCommand::ReopenClosed.into()));
        let mut screen = telling_in(Message::TabsArchived(3), undo, false);
        screen.click(button(name).within(toast(ID)));
        assert_eq!(screen.messages(), [Command::from(ToastCommand::Act(ID))]);
        assert!(screen.state().window().toasts.is_empty());
    }
}

#[test]
fn a_message_can_be_sent_away() {
    let mut screen = telling(Message::AddressCopied);
    screen.click(button("Dismiss").within(toast(ID)));
    assert_eq!(
        screen.messages(),
        [Command::from(ToastCommand::Dismiss(ID))]
    );
}

#[test]
fn a_message_leaves_by_itself() {
    let mut screen = telling(Message::AddressCopied);
    screen.advance(1_000.0);
    assert!(screen.exists(toast(ID)), "there is time to read it");
    screen.advance(LONG);
    assert!(!screen.exists(toast(ID)));
    assert!(screen.state().window().toasts.is_empty());
}

#[test]
fn a_message_stays_while_the_pointer_is_on_it() {
    let mut screen = telling(Message::AddressCopied);
    screen.advance(1_000.0);
    screen.hover(toast(ID));
    screen.advance(LONG);
    assert!(screen.exists(toast(ID)));
    screen.leave();
    screen.advance(LONG);
    assert!(!screen.exists(toast(ID)));
}

#[test]
fn an_offer_leaves_more_time_than_a_word() {
    let undo = Some((Offer::Undo, TabCommand::ReopenClosed.into()));
    let mut brief = telling(Message::TabsArchived(3));
    let mut offered = telling_in(Message::TabsArchived(3), undo, false);
    for screen in [&mut brief, &mut offered] {
        screen.advance(6_000.0);
    }
    assert!(!brief.exists(toast(ID)) && offered.exists(toast(ID)));
}

#[test]
fn several_messages_pile_up_with_the_last_one_lowest() {
    let (mut browser, _) = reading();
    let last = ToastId(ID.0 + 1);
    tell(&mut browser, ID, Message::AddressCopied, None);
    tell(
        &mut browser,
        last,
        Message::Problem(Problem::SplitFull),
        None,
    );
    let card = browser.state().layout(browser.window()).card;
    let mut screen = screen(browser);
    screen.advance(1_000.0);
    let [above, below] = [ID, last].map(|id| screen.bounds(toast(id)));
    assert!(above.y + above.height < below.y);
    assert!(below.y + below.height < card.y + card.height);
    let middle = below.x + below.width / 2.0;
    assert!(
        (middle - card.center().x).abs() < 1.0,
        "in the middle of the card"
    );
}
