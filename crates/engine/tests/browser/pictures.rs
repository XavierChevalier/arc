//! What the engine paints, kept until a check looks at it.

use crate::session::{Outcome, Session};
use solstice_application::ports::engine::{FrameLayer, FrameSink, PageFrame};
use solstice_domain::ids::TabId;

pub(crate) struct Picture {
    pub(crate) tab: TabId,
    pub(crate) layer: FrameLayer,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pixels: Vec<u8>,
}

impl Picture {
    /// Red, green and blue at a place given in physical pixels.
    pub(crate) fn color(&self, x: u32, y: u32) -> [u8; 3] {
        let start = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels
            .get(start..start + 3)
            .map_or([0; 3], |bgr| [bgr[2], bgr[1], bgr[0]])
    }
}

#[derive(Default)]
pub(crate) struct Pictures(pub(crate) Vec<Picture>);

impl FrameSink for Pictures {
    fn paint(&mut self, frame: PageFrame<'_>) {
        self.0
            .retain(|old| (old.tab, layer(old.layer)) != (frame.tab, layer(frame.layer)));
        self.0.push(Picture {
            tab: frame.tab,
            layer: frame.layer,
            width: frame.width,
            height: frame.height,
            pixels: frame.pixels.to_vec(),
        });
    }
}

fn layer(layer: FrameLayer) -> u8 {
    u8::from(matches!(layer, FrameLayer::Popup(_)))
}

impl Session {
    /// Waits for a picture that satisfies `accept`.
    pub(crate) fn picture(
        &mut self,
        tab: TabId,
        what: &str,
        accept: impl Fn(&Picture) -> bool,
    ) -> Outcome {
        self.wait(what, |session| {
            let mut pictures = session.pictures.0.iter();
            pictures
                .any(|picture| picture.tab == tab && accept(picture))
                .then_some(())
        })
    }

    pub(crate) fn forget_pictures(&mut self) {
        self.pictures.0.clear();
    }

    pub(crate) fn has_picture(&self, tab: TabId) -> bool {
        self.pictures.0.iter().any(|picture| picture.tab == tab)
    }
}
