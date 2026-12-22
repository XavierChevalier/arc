//! Pictures that come from outside: icons of sites, images of boards, captures.

use solstice_domain::geometry::Size;
use solstice_ui::scene::TextureId;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImageKey {
    /// The address of the icon of a site.
    Favicon(String),
    /// The name of an image kept for boards.
    Asset(String),
    /// A picture taken of a page, by its number.
    Capture(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub texture: TextureId,
    /// In pixels of the image.
    pub size: Size,
}

/// Views ask for the pictures they need. One that is not ready is loaded in the background, and
/// the window is drawn again when it arrives.
pub trait Images {
    fn picture(&self, key: &ImageKey) -> Option<Picture>;

    /// Whether the fonts have a drawing for this text. Emoji come from the system, which may have
    /// none.
    fn draws(&self, _text: &str) -> bool {
        true
    }
}

/// Nothing is ever ready.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoImages;

impl Images for NoImages {
    fn picture(&self, _key: &ImageKey) -> Option<Picture> {
        None
    }
}
