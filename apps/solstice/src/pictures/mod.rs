//! The pictures that views ask for: icons of sites, images of boards, captures.
//!
//! A view asks and goes on without; a thread finds the file and decodes it, and the window is
//! drawn again when the picture arrives.

mod decode;
mod drawing;
mod shelf;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use decode::testing;

pub(crate) use decode::{decode, measure};

use crate::workers::{Answer, Answers};
use decode::Bitmap;
use shelf::Shelf;
use solstice_application::State;
use solstice_application::ports::storage::{Assets, FaviconCache};
use solstice_application::ports::system::{AskId, FetchError, FetchPurpose, FetchRequest, Fetched};
use solstice_domain::geometry::Size;
use solstice_domain::ids::WindowId;
use solstice_domain::time::{DAY, Timestamp};
use solstice_render::Pictures;
use solstice_storage::{Background, FileAssets, SqliteHistory};
use solstice_ui::Fonts;
use solstice_views::{ImageKey, Images, Picture};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::sync::Arc;

/// Pixels kept for pictures that are not on screen any more.
const BUDGET: usize = 96 * 1024 * 1024;
/// Icons are never shown larger than 32 logical pixels, on screens of any density.
const ICON_SIDE: u32 = 64;
const IMAGE_SIDE: u32 = 2_048;
const CAPTURE_SIDE: u32 = 4_096;
/// Sites rarely change their icon.
const ICON_LIFE: i64 = 30 * DAY;

/// Files that a thread reads.
#[derive(Debug)]
struct Sources {
    icons: SqliteHistory,
    assets: FileAssets,
}

/// What the thread found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Finding {
    Ready(ImageKey, Bitmap),
    /// The icon at this address was never downloaded.
    NotHere(String),
    Unusable(ImageKey),
}

/// An icon being downloaded.
#[derive(Debug)]
struct Download {
    url: String,
    /// Shown by private pages only: it must leave no trace.
    private: bool,
}

#[derive(Debug)]
pub(crate) struct Gallery {
    shelf: RefCell<Shelf>,
    fonts: Fonts,
    thread: Background<Sources>,
    answers: Answers,
    downloads: HashMap<AskId, Download>,
}

impl Images for Gallery {
    fn picture(&self, key: &ImageKey) -> Option<Picture> {
        self.shelf.borrow_mut().look(key)
    }

    fn draws(&self, text: &str) -> bool {
        self.fonts.can_draw(text)
    }
}

impl Gallery {
    pub(crate) fn new(
        icons: SqliteHistory,
        assets: FileAssets,
        fonts: Fonts,
        answers: Answers,
        now: Timestamp,
    ) -> io::Result<Self> {
        let thread = Background::spawn("pictures", Sources { icons, assets })?;
        thread.submit(move |sources| {
            if let Err(error) = sources.icons.remove_expired_favicons(now) {
                tracing::warn!(%error, "old icons were not removed");
            }
        });
        Ok(Self {
            shelf: RefCell::new(Shelf::new(BUDGET)),
            fonts,
            thread,
            answers,
            downloads: HashMap::new(),
        })
    }

    /// To be called when the view of a window is complete.
    pub(crate) fn drawn(&mut self, window: WindowId, state: &State, now: Timestamp) {
        self.shelf.get_mut().drawn(window);
        for key in self.shelf.get_mut().take_wanted() {
            self.look_for(key, state, now);
        }
    }

    pub(crate) fn window_closed(&mut self, window: WindowId) {
        self.shelf.get_mut().window_closed(window);
    }

    /// Textures do not survive the graphics device.
    pub(crate) fn clear(&mut self) {
        self.shelf.get_mut().clear();
    }

    /// Whether views should ask again for what was missing.
    pub(crate) fn try_again(&mut self, now: Timestamp) -> bool {
        self.shelf.get_mut().try_again(now)
    }

    fn look_for(&self, key: ImageKey, state: &State, now: Timestamp) {
        match &key {
            ImageKey::Favicon(url) if url.starts_with("data:") => {
                let url = url.clone();
                self.work(key, ICON_SIDE, move |_| embedded(&url));
            }
            ImageKey::Favicon(url) => self.look_for_icon(url.clone(), now),
            ImageKey::Asset(name) => {
                let name = name.clone();
                self.work(key, IMAGE_SIDE, move |sources| {
                    let found = sources.assets.load(&name);
                    found
                        .inspect_err(|error| tracing::warn!(%error, "a picture cannot be read"))
                        .ok()
                        .flatten()
                });
            }
            ImageKey::Capture(id) => {
                let png = captured(state, *id);
                self.work(key, CAPTURE_SIDE, move |_| png.map(|png| png.to_vec()));
            }
        }
    }

    /// Finds the bytes of a picture and decodes them, on the thread.
    fn work(
        &self,
        key: ImageKey,
        side: u32,
        find: impl FnOnce(&mut Sources) -> Option<Vec<u8>> + Send + 'static,
    ) {
        let answers = self.answers.clone();
        self.thread.submit(move |sources| {
            let bytes = find(sources);
            answers.send(Answer::Picture(develop(key, bytes.as_deref(), side)));
        });
    }

    fn look_for_icon(&self, url: String, now: Timestamp) {
        let answers = self.answers.clone();
        self.thread.submit(move |sources| {
            let bytes = sources.icons.favicon(&url, now).unwrap_or_else(|error| {
                tracing::warn!(%error, "the icons cannot be read");
                None
            });
            answers.send(Answer::Picture(match bytes {
                Some(bytes) => develop(ImageKey::Favicon(url), Some(&bytes), ICON_SIDE),
                None => Finding::NotHere(url),
            }));
        });
    }

    /// The request that gets an icon, if a page on this computer gave its address.
    pub(crate) fn download(
        &mut self,
        ask: AskId,
        url: String,
        state: &State,
        now: Timestamp,
    ) -> Option<FetchRequest> {
        let Some(page) = PageWithIcon::find(state, &url) else {
            self.shelf.get_mut().give_up(ImageKey::Favicon(url), now);
            return None;
        };
        let request = FetchRequest {
            url: url.clone(),
            purpose: FetchPurpose::Favicon,
            from_page: Some(page.address),
        };
        let private = page.is_private;
        self.downloads.insert(ask, Download { url, private });
        Some(request)
    }

    /// Takes the answer to a [`Self::download`]; `false` if it was about something else.
    pub(crate) fn downloaded(
        &mut self,
        ask: AskId,
        result: &Result<Fetched, FetchError>,
        now: Timestamp,
    ) -> bool {
        let Some(Download { url, private }) = self.downloads.remove(&ask) else {
            return false;
        };
        let bytes = match result {
            Ok(fetched) => fetched.bytes.clone(),
            Err(error) => {
                tracing::debug!(%error, "an icon was not downloaded");
                self.shelf.get_mut().give_up(ImageKey::Favicon(url), now);
                return true;
            }
        };
        let answers = self.answers.clone();
        self.thread.submit(move |sources| {
            let finding = develop(ImageKey::Favicon(url.clone()), Some(&bytes), ICON_SIDE);
            if matches!(finding, Finding::Ready(..))
                && !private
                && let Err(error) = sources
                    .icons
                    .store_favicon(&url, &bytes, now.plus(ICON_LIFE))
            {
                tracing::warn!(%error, "an icon was not kept");
            }
            answers.send(Answer::Picture(finding));
        });
        true
    }

    /// Puts a decoded picture where scenes find it.
    pub(crate) fn hang(
        &mut self,
        key: ImageKey,
        bitmap: &Bitmap,
        textures: &mut Pictures,
        now: Timestamp,
    ) {
        let size = Size::new(bitmap.width as f32, bitmap.height as f32);
        let shelf = self.shelf.get_mut();
        let (texture, leaving) = shelf.put(&key, size, bitmap.data.len());
        for texture in leaving {
            textures.remove(texture);
        }
        if let Err(error) = textures.update(texture, &bitmap.pixels(), &[]) {
            tracing::warn!(%error, "a picture cannot be shown");
            shelf.give_up(key, now);
        }
    }

    pub(crate) fn give_up(&mut self, key: ImageKey, now: Timestamp) {
        self.shelf.get_mut().give_up(key, now);
    }
}

fn develop(key: ImageKey, bytes: Option<&[u8]>, side: u32) -> Finding {
    let Some(bytes) = bytes else {
        return Finding::Unusable(key);
    };
    match decode(bytes, side) {
        Ok(bitmap) => Finding::Ready(key, bitmap),
        Err(error) => {
            tracing::debug!(%error, "a picture cannot be read");
            Finding::Unusable(key)
        }
    }
}

/// The content of a `data:` address.
fn embedded(url: &str) -> Option<Vec<u8>> {
    if url.len() as u64 > 2 * FetchPurpose::Favicon.max_bytes() {
        return None;
    }
    let (bytes, _) = data_url::DataUrl::process(url).ok()?.decode_to_vec().ok()?;
    Some(bytes)
}

fn captured(state: &State, id: u64) -> Option<Arc<[u8]>> {
    use solstice_application::features::capture::CaptureStep;
    let mut captures = state.windows.values().filter_map(|window| window.capture());
    captures.find_map(|capture| match &capture.step {
        CaptureStep::Done(picture) if picture.id == id => Some(Arc::clone(&picture.png)),
        _ => None,
    })
}

/// Who gave the address of an icon.
struct PageWithIcon {
    address: String,
    is_private: bool,
}

impl PageWithIcon {
    /// Prefers a page that is not private: the icon can then be kept.
    fn find(state: &State, icon: &str) -> Option<Self> {
        let tabs = |is_private: bool| {
            let workspace = if is_private {
                state.private.as_ref()
            } else {
                Some(&*state.workspace)
            };
            workspace.into_iter().flat_map(move |workspace| {
                workspace
                    .tabs()
                    .map(move |tab| (tab.favicon.as_deref(), &tab.url, is_private))
            })
        };
        let live = state
            .pages
            .values()
            .map(|page| (page.favicon.as_deref(), &page.page.url, page.is_private()));
        let mut users = live
            .chain(tabs(false))
            .chain(tabs(true))
            .filter(|(favicon, _, _)| *favicon == Some(icon))
            .map(|(_, address, is_private)| Self {
                address: address.clone(),
                is_private,
            });
        let first = users.next()?;
        if first.is_private {
            Some(users.find(|user| !user.is_private).unwrap_or(first))
        } else {
            Some(first)
        }
    }
}
