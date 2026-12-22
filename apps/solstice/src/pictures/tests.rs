use super::testing::png;
use super::{Finding, Gallery};
use crate::workers::{Answer, Answers};
use solstice_application::ports::system::{AskId, FetchError, Fetched};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::time::{DAY, Timestamp};
use solstice_storage::{FileAssets, SqliteHistory};
use solstice_testkit::browser::Browser;
use solstice_ui::Fonts;
use solstice_views::{ImageKey, Images as _};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

const NOW: Timestamp = Timestamp(1_800_000_000_000);
const WINDOW: WindowId = WindowId(1);
const ASK: AskId = AskId(1);
const PAGE: &str = "https://example.com/news";
const ICON: &str = "https://cdn.example.com/icon.png";
/// Far more than any test needs: only a failure takes that long.
const LIMIT: Duration = Duration::from_secs(20);

struct Wall {
    gallery: Gallery,
    answers: Receiver<Answer>,
    browser: Browser,
}

impl Wall {
    fn new(directory: &Path) -> Self {
        let (sender, answers) = Answers::new(Arc::new(|| {}));
        let icons = SqliteHistory::open(directory.join("history.db")).unwrap();
        let assets = FileAssets::open(directory.join("assets")).unwrap();
        Self {
            gallery: Gallery::new(icons, assets, Fonts::embedded(), sender, NOW).unwrap(),
            answers,
            browser: Browser::new(),
        }
    }

    /// Opens a page that announces an icon.
    fn open(&mut self, icon: &str) -> TabId {
        let tab = self.browser.open(PAGE);
        self.browser.arrange(|state| {
            state.pages.get_mut(&tab).unwrap().favicon = Some(icon.into());
        });
        tab
    }

    fn look(&mut self, key: &ImageKey) -> Finding {
        assert!(self.gallery.picture(key).is_none());
        self.gallery.drawn(WINDOW, self.browser.state(), NOW);
        self.finding()
    }

    fn finding(&self) -> Finding {
        match self.answers.recv_timeout(LIMIT).unwrap() {
            Answer::Picture(finding) => finding,
            other => panic!("unexpected answer: {other:?}"),
        }
    }

    /// Looks for an icon and downloads it.
    fn fetch(&mut self) -> Finding {
        let missing = self.look(&icon());
        assert_eq!(missing, Finding::NotHere(ICON.into()));
        let state = self.browser.state();
        let request = self.gallery.download(ASK, ICON.into(), state, NOW);
        assert_eq!(request.unwrap().from_page.as_deref(), Some(PAGE));
        let fetched = Fetched {
            url: ICON.into(),
            mime_type: "image/png".into(),
            bytes: png(16, 16, [255, 0, 0, 255]),
        };
        assert!(self.gallery.downloaded(ASK, &Ok(fetched), NOW));
        self.finding()
    }
}

fn icon() -> ImageKey {
    ImageKey::Favicon(ICON.into())
}

fn is_ready(finding: &Finding) -> bool {
    matches!(finding, Finding::Ready(..))
}

#[test]
fn an_icon_is_downloaded_once_and_kept_for_the_next_launch() {
    let directory = tempfile::tempdir().unwrap();
    {
        let mut wall = Wall::new(directory.path());
        wall.open(ICON);
        assert!(is_ready(&wall.fetch()));
    }
    let mut wall = Wall::new(directory.path());
    assert!(is_ready(&wall.look(&icon())));
}

#[test]
fn the_icon_of_a_private_page_is_not_kept() {
    let directory = tempfile::tempdir().unwrap();
    {
        let mut wall = Wall::new(directory.path());
        let tab = wall.open(ICON);
        wall.browser.arrange(|state| {
            use solstice_application::ports::engine::StorageKind;
            use solstice_domain::ids::ProfileId;
            state.pages.get_mut(&tab).unwrap().storage = StorageKind::Ephemeral(ProfileId(9));
        });
        assert!(is_ready(&wall.fetch()));
    }
    let mut wall = Wall::new(directory.path());
    assert_eq!(wall.look(&icon()), Finding::NotHere(ICON.into()));
}

#[test]
fn an_address_no_page_gave_is_not_fetched() {
    let directory = tempfile::tempdir().unwrap();
    let mut wall = Wall::new(directory.path());
    let state = wall.browser.state();
    assert_eq!(wall.gallery.download(ASK, ICON.into(), state, NOW), None);
}

#[test]
fn an_icon_given_inside_the_page_needs_no_download() {
    let directory = tempfile::tempdir().unwrap();
    let mut wall = Wall::new(directory.path());
    let url = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 4 4'%3E\
               %3Crect width='4' height='4'/%3E%3C/svg%3E";
    assert!(is_ready(&wall.look(&ImageKey::Favicon(url.into()))));
}

#[test]
fn a_file_that_is_not_an_image_is_given_up() {
    let directory = tempfile::tempdir().unwrap();
    let mut wall = Wall::new(directory.path());
    let url = "data:text/html,<h1>404</h1>";
    let key = ImageKey::Favicon(url.into());
    assert_eq!(wall.look(&key), Finding::Unusable(key));
}

#[test]
fn a_download_that_failed_is_asked_again_much_later() {
    let directory = tempfile::tempdir().unwrap();
    let mut wall = Wall::new(directory.path());
    wall.open(ICON);
    wall.look(&icon());
    let state = wall.browser.state();
    wall.gallery.download(ASK, ICON.into(), state, NOW).unwrap();
    let failure = Err(FetchError::TimedOut);
    assert!(wall.gallery.downloaded(ASK, &failure, NOW));
    assert!(!wall.gallery.try_again(NOW.plus(1_000)));
    assert!(wall.gallery.try_again(NOW.plus(DAY)));
}

#[test]
fn answers_to_other_questions_are_left_alone() {
    let directory = tempfile::tempdir().unwrap();
    let mut wall = Wall::new(directory.path());
    let failure = Err(FetchError::Cancelled);
    assert!(!wall.gallery.downloaded(ASK, &failure, NOW));
}

#[test]
fn an_image_of_a_board_is_found_by_its_name() {
    use solstice_application::ports::storage::Assets as _;
    let directory = tempfile::tempdir().unwrap();
    let assets = FileAssets::open(directory.path().join("assets")).unwrap();
    let name = assets.store(&png(3_000, 10, [1, 2, 3, 255])).unwrap();
    let mut wall = Wall::new(directory.path());
    let Finding::Ready(_, bitmap) = wall.look(&ImageKey::Asset(name)) else {
        panic!("the image");
    };
    assert_eq!(bitmap.width, super::IMAGE_SIDE);
}
