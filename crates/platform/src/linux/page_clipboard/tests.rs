use super::*;
use crate::reporter::testing::{next, wait_until};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

/// Longer than what X11 carries in one piece.
const LONG: usize = 1_000_000;

/// A display of its own for each test.
struct PrivateDisplay {
    server: Child,
    name: String,
}

impl PrivateDisplay {
    /// `None` on machines without a display in memory, where the test has nothing to say.
    fn start() -> Option<Self> {
        let mut server = Command::new("Xvfb")
            .args(["-displayfd", "1", "-nolisten", "tcp"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut number = String::new();
        BufReader::new(server.stdout.take()?)
            .read_line(&mut number)
            .ok()?;
        let name = format!(":{}", number.trim());
        Some(Self { server, name })
    }
}

impl Drop for PrivateDisplay {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// An application of X11 that copied something, until dropped.
struct Copier {
    caller: Caller,
    thread: Option<JoinHandle<()>>,
}

impl Copier {
    /// Owns the clipboard and gives it to nobody.
    fn refuse(display: &PrivateDisplay) -> Self {
        Self::copy(display, &[])
    }

    fn copy(display: &PrivateDisplay, content: &[(&str, Vec<u8>)]) -> Self {
        let mut clipboard = Clipboard::connect(Some(&display.name), 0).unwrap();
        let caller = clipboard.caller();
        let content: Content = owned(content);
        clipboard.take().unwrap();
        assert_eq!(clipboard.owner().unwrap(), Owner::Us);
        let thread = thread::spawn(move || {
            loop {
                let request = match clipboard.next(None).unwrap() {
                    Some(News::Dismissed) => return,
                    Some(News::Asked(request)) => request,
                    _ => continue,
                };
                let answer = match clipboard.wanted(&request).unwrap() {
                    None if content.is_empty() => Answer::Nothing,
                    None => Answer::Types(content.iter().map(|(name, _)| name.clone()).collect()),
                    Some(name) => form(&content, &name)
                        .map_or(Answer::Nothing, |bytes| Answer::Content(bytes.to_vec())),
                };
                clipboard.answer(&request, answer).unwrap();
            }
        });
        Self {
            caller,
            thread: Some(thread),
        }
    }
}

impl Drop for Copier {
    fn drop(&mut self) {
        self.caller.dismiss();
        let _ = self.thread.take().unwrap().join();
    }
}

fn owned(content: &[(&str, Vec<u8>)]) -> Content {
    let content = content.iter();
    content
        .map(|(name, bytes)| ((*name).to_owned(), bytes.clone()))
        .collect()
}

/// A desktop whose applications have copied something.
struct PretendDesk {
    content: Arc<Mutex<Content>>,
    written: Sender<Content>,
}

impl PretendDesk {
    fn with(content: &[(&str, Vec<u8>)]) -> (Self, Receiver<Content>) {
        let (written, copies) = channel();
        let content = Arc::new(Mutex::new(owned(content)));
        (Self { content, written }, copies)
    }
}

impl Desk for PretendDesk {
    fn types(&mut self) -> Vec<String> {
        let content = self.content.lock().unwrap();
        content.iter().map(|(name, _)| name.clone()).collect()
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        form(&self.content.lock().unwrap(), name).map(<[u8]>::to_vec)
    }

    fn write(&mut self, content: Content) {
        self.content.lock().unwrap().clone_from(&content);
        self.written.send(content).unwrap();
    }
}

/// Applications of these tests are pages, unless `process` is that of nobody.
fn open_beside(
    display: &PrivateDisplay,
    process: u32,
    content: &[(&str, Vec<u8>)],
) -> (PageClipboard, Receiver<Content>) {
    let (desk, copies) = PretendDesk::with(content);
    (open_on(display, process, desk), copies)
}

fn open_on(display: &PrivateDisplay, process: u32, desk: PretendDesk) -> PageClipboard {
    let desk = |caller: Caller| {
        // As the desktop does when we start to listen.
        caller.call();
        Some(desk)
    };
    PageClipboard::on(Some(&display.name), process, desk).unwrap()
}

fn pasted(display: &PrivateDisplay, name: &str) -> Result<Vec<u8>, Failure> {
    Clipboard::connect(Some(&display.name), 0)?.read(name)
}

#[test]
fn what_a_page_copies_is_given_to_the_desktop() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let (_pages, copies) = open_beside(&display, process::id(), &[]);
    let content = [
        ("text/html", b"<b>tea</b>".to_vec()),
        ("text/plain", b"tea".to_vec()),
        (PICTURE, vec![7; LONG]),
    ];
    let _page = Copier::copy(&display, &content);
    // Too long to be shown.
    let is_whole = next(&copies) == owned(&content);
    assert!(is_whole);
}

#[test]
fn a_page_pastes_what_the_desktop_has() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let long = vec![7; LONG];
    let content = [
        ("text/plain;charset=utf-8", "thé".into()),
        (PICTURE, long.clone()),
    ];
    let (_pages, _copies) = open_beside(&display, process::id(), &content);
    let text = wait_until(|| pasted(&display, "UTF8_STRING").ok());
    assert_eq!(text, "thé".as_bytes());
    assert!(pasted(&display, PICTURE).unwrap() == long);
    assert!(pasted(&display, "text/html").is_err());
}

#[test]
fn what_an_application_of_x11_copied_before_the_desktop_is_not_pasted() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let _old = Copier::copy(&display, &[("text/plain", b"old".to_vec())]);
    let new = [("text/plain", b"new".to_vec())];
    let (_pages, _copies) = open_beside(&display, 0, &new);
    wait_until(|| (pasted(&display, "text/plain").ok()? == b"new").then_some(()));
}

/// The desktop of KDE gives its clipboard to X11 while a window of X11 is active, then takes it back.
#[test]
fn a_page_still_pastes_what_the_desktop_has_when_x11_is_left_with_nothing() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let tea = [("text/plain", b"tea".to_vec())];
    let (_pages, _copies) = open_beside(&display, process::id(), &tea);
    wait_until(|| pasted(&display, "text/plain").ok());
    drop(Copier::copy(&display, &tea));
    let text = wait_until(|| pasted(&display, "text/plain").ok());
    assert_eq!(text, b"tea");
}

/// Sway and its family own the clipboard of X11 at all times, for windows of X11 only.
#[test]
fn a_page_still_pastes_what_the_desktop_has_when_the_desktop_refuses_it_to_x11() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let tea = [("text/plain", b"tea".to_vec())];
    let (_pages, _copies) = open_beside(&display, process::id(), &tea);
    wait_until(|| pasted(&display, "text/plain").ok());
    let _desktop = Copier::refuse(&display);
    let text = wait_until(|| pasted(&display, "text/plain").ok());
    assert_eq!(text, b"tea");
}

/// Its own content would be lost: it would ask us for it, and we would ask it.
#[test]
fn a_desktop_that_believes_that_we_copied_something_has_its_clipboard_back() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let (desk, _copies) = PretendDesk::with(&[("text/plain", b"tea".to_vec())]);
    let content = Arc::clone(&desk.content);
    let pages = open_on(&display, process::id(), desk);
    let mut application = Clipboard::connect(Some(&display.name), 0).unwrap();
    let offered = wait_until(|| application.types().ok());
    *content.lock().unwrap() = offered.into_iter().map(|name| (name, Vec::new())).collect();
    pages.caller.call();
    wait_until(|| (application.owner().unwrap() == Owner::Nobody).then_some(()));
}

/// What happens to an application of X11 that has just copied `copied`, when the desktop has
/// `present` and `news` arrive: whether it still owns the clipboard.
fn keeps_the_clipboard(copied: &str, present: &str, news: &News) -> Option<bool> {
    let display = PrivateDisplay::start()?;
    let _application = Copier::copy(&display, &[("text/plain", copied.into())]);
    let (desk, _copies) = PretendDesk::with(&[("text/plain", present.into())]);
    let mut carrier = Carrier {
        clipboard: Clipboard::connect(Some(&display.name), 0).unwrap(),
        desk: Some(desk),
        shared: Arc::default(),
        looks_at: None,
        is_desktop_newer: false,
    };
    carrier.handle(news).unwrap();
    carrier.look().unwrap();
    Some(carrier.clipboard.owner().unwrap() == Owner::Stranger)
}

#[test]
fn a_desktop_that_shares_by_itself_is_left_alone() {
    assert_ne!(
        keeps_the_clipboard("same", "same", &News::Called),
        Some(false)
    );
}

#[test]
fn what_an_application_of_x11_has_just_copied_is_not_taken_away() {
    assert_ne!(
        keeps_the_clipboard("new", "old", &News::Changed),
        Some(false)
    );
    assert_ne!(keeps_the_clipboard("old", "new", &News::Called), Some(true));
}

#[test]
fn our_interface_has_what_a_page_copied_without_asking_it() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let nobody = |_: Caller| None::<PretendDesk>;
    let pages = PageClipboard::on(Some(&display.name), process::id(), nobody).unwrap();
    assert_eq!(pages.copied(), Copied::Elsewhere);
    let _page = Copier::copy(&display, &[("text/plain", b"tea".to_vec())]);
    let content = wait_until(|| match pages.copied() {
        Copied::InPage(content) => content,
        Copied::Elsewhere => panic!("a page copied it"),
    });
    assert_eq!(text(&content).as_deref(), Some("tea"));
}

#[test]
fn what_our_interface_copies_is_not_taken_for_what_a_page_did() {
    let Some(display) = PrivateDisplay::start() else {
        return;
    };
    let nobody = |_: Caller| None::<PretendDesk>;
    let pages = PageClipboard::on(Some(&display.name), process::id(), nobody).unwrap();
    let _interface = Copier::copy(&display, &[("text/plain", b"secret".to_vec())]);
    pages.interface_copied();
    assert_eq!(pages.copied(), Copied::Elsewhere);
}
