//! The pictures of pages: from Chromium to the graphics card, then to their place in a window.

use super::fitting::Sight;
use solstice_application::ports::engine::{FrameLayer, FrameSink, PageFrame};
use solstice_domain::geometry::Rect as PageRect;
use solstice_domain::ids::TabId;
use solstice_render::{Pictures, PixelRect, Pixels};
use solstice_ui::SurfacePlacement;
use solstice_ui::scene::{Command, Corners, Picture, Rect, Scene, TextureId};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Tells the drop-down of a page from the page itself. Tabs are numbered from one, and no session
/// reaches this number.
const MENU: u64 = 1 << 63;
/// Pages out of sight whose picture is kept, to show them at once when the user comes back. The
/// others are painted again by Chromium: a hundred pages must not fill the graphics memory.
const KEPT: usize = 8;

const fn page_texture(tab: TabId) -> TextureId {
    TextureId::Page(tab.0)
}

const fn menu_texture(tab: TabId) -> TextureId {
    TextureId::Page(tab.0 | MENU)
}

#[derive(Debug, Default)]
pub(super) struct PagePictures {
    open: BTreeSet<TabId>,
    /// Asked to close; Chromium may still paint them.
    closing: BTreeSet<TabId>,
    /// The drop-downs shown over pages, in the coordinates of their page.
    menus: BTreeMap<TabId, PageRect>,
    fresh: BTreeSet<TabId>,
    sights: BTreeMap<TabId, Sight>,
    /// Out of sight, the last one hidden comes last.
    hidden: VecDeque<TabId>,
}

impl PagePictures {
    pub(super) fn opened(&mut self, tab: TabId) {
        self.closing.remove(&tab);
        self.open.insert(tab);
    }

    pub(super) fn closing(&mut self, tab: TabId, textures: Option<&mut Pictures>) {
        if self.open.remove(&tab) {
            self.closing.insert(tab);
        }
        self.forget(tab, textures);
    }

    pub(super) fn closed(&mut self, tab: TabId, textures: Option<&mut Pictures>) {
        self.open.remove(&tab);
        self.closing.remove(&tab);
        self.forget(tab, textures);
    }

    pub(super) fn shown(&mut self, tab: TabId, visible: bool, textures: Option<&mut Pictures>) {
        self.hidden.retain(|other| *other != tab);
        if visible {
            return;
        }
        self.hidden.push_back(tab);
        if self.hidden.len() > KEPT
            && let Some(oldest) = self.hidden.pop_front()
            && let Some(textures) = textures
        {
            textures.remove(page_texture(oldest));
            self.sights.remove(&oldest);
        }
    }

    /// Chromium paints them again with their page.
    pub(super) fn forget_menus(&mut self) {
        self.menus.clear();
    }

    fn forget(&mut self, tab: TabId, textures: Option<&mut Pictures>) {
        self.hidden.retain(|other| *other != tab);
        self.menus.remove(&tab);
        self.fresh.remove(&tab);
        self.sights.remove(&tab);
        if let Some(textures) = textures {
            textures.remove(page_texture(tab));
            textures.remove(menu_texture(tab));
        }
    }

    /// Whether Chromium still has pages to take care of.
    pub(super) fn any(&self) -> bool {
        !self.open.is_empty() || !self.closing.is_empty()
    }

    /// The pages painted since the last call.
    pub(super) fn take_fresh(&mut self) -> BTreeSet<TabId> {
        std::mem::take(&mut self.fresh)
    }

    pub(super) const fn painter<'a>(
        &'a mut self,
        textures: Option<&'a mut Pictures>,
    ) -> Painter<'a> {
        Painter {
            pages: self,
            textures,
        }
    }

    /// The scene with the pages in `places` at their own size, and their open drop-downs above.
    pub(super) fn composed<'a>(
        &self,
        scene: &'a Scene,
        places: &[SurfacePlacement],
        scale: f32,
    ) -> Cow<'a, Scene> {
        let fitted = |command: &Command| {
            let Command::Picture(page) = command else {
                return None;
            };
            let place = |place: &SurfacePlacement| {
                page.texture == TextureId::Page(place.surface) && page.rect == place.rect
            };
            // Elsewhere, a page is the small picture of itself.
            let place = places.iter().find(|it| place(it))?;
            self.sights.get(&TabId(place.surface))?.fitted(page, scale)
        };
        if self.menus.is_empty() && !scene.commands.iter().any(|it| fitted(it).is_some()) {
            return Cow::Borrowed(scene);
        }
        let mut commands = Vec::with_capacity(scene.commands.len() + self.menus.len());
        for command in &scene.commands {
            match fitted(command) {
                Some(page) => commands.extend(page),
                None => commands.push(command.clone()),
            }
            if let Command::Picture(page) = command
                && let TextureId::Page(tab) = page.texture
                && let Some(menu) = self.menus.get(&TabId(tab))
            {
                commands.push(Command::Picture(Picture {
                    texture: menu_texture(TabId(tab)),
                    rect: Rect {
                        x: page.rect.x + menu.x,
                        y: page.rect.y + menu.y,
                        width: menu.width,
                        height: menu.height,
                    },
                    source: Rect::UNIT,
                    corners: Corners::default(),
                    opacity: page.opacity,
                }));
            }
        }
        Cow::Owned(Scene { commands })
    }
}

/// Receives the frames of Chromium.
pub(super) struct Painter<'a> {
    pages: &'a mut PagePictures,
    textures: Option<&'a mut Pictures>,
}

impl FrameSink for Painter<'_> {
    fn paint(&mut self, frame: PageFrame<'_>) {
        let tab = frame.tab;
        let Some(textures) = self.textures.as_deref_mut() else {
            return;
        };
        if !self.pages.open.contains(&tab) {
            return;
        }
        let texture = match frame.layer {
            FrameLayer::View => page_texture(tab),
            FrameLayer::Popup(Some(place)) => {
                self.pages.menus.insert(tab, place);
                menu_texture(tab)
            }
            FrameLayer::Popup(None) => {
                self.pages.menus.remove(&tab);
                textures.remove(menu_texture(tab));
                self.pages.fresh.insert(tab);
                return;
            }
        };
        let pixels = Pixels::from_page(frame.pixels, frame.width, frame.height);
        let damage: Vec<_> = frame.damage.iter().map(damaged).collect();
        match textures.update(texture, &pixels, &damage) {
            Ok(()) => {
                if matches!(frame.layer, FrameLayer::View) {
                    let sight = Sight::of(frame.pixels, frame.width, frame.height);
                    self.pages.sights.insert(tab, sight);
                }
                self.pages.fresh.insert(tab);
            }
            Err(error) => tracing::error!(%error, "a page cannot be shown"),
        }
    }
}

fn damaged(&[x, y, width, height]: &[u32; 4]) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_render::{AdapterChoice, Offscreen};

    const TAB: TabId = TabId(4);

    fn page(tab: TabId) -> Command {
        Command::Picture(Picture {
            texture: page_texture(tab),
            rect: Rect {
                x: 100.0,
                y: 10.0,
                width: 500.0,
                height: 400.0,
            },
            source: Rect::UNIT,
            corners: Corners::default(),
            opacity: 0.5,
        })
    }

    fn frame(tab: TabId, layer: FrameLayer) -> PageFrame<'static> {
        PageFrame {
            tab,
            layer,
            width: 1,
            height: 1,
            pixels: &[9, 9, 9, 255],
            damage: &[],
        }
    }

    /// `None` on machines without any graphics driver.
    fn screen() -> Option<Offscreen> {
        Offscreen::new(AdapterChoice::Software).ok()
    }

    #[test]
    fn a_drop_down_is_drawn_right_above_its_page() {
        let Some(mut screen) = screen() else { return };
        let mut pages = PagePictures::default();
        pages.opened(TAB);
        let place = PageRect::new(20.0, 30.0, 80.0, 60.0);
        let layer = FrameLayer::Popup(Some(place));
        let mut painter = pages.painter(Some(screen.renderer().pictures()));
        painter.paint(frame(TAB, layer));

        let scene = Scene {
            commands: vec![page(TabId(3)), page(TAB), Command::Pop],
        };
        let drawn = pages.composed(&scene, &[], 1.0);
        let Command::Picture(menu) = &drawn.commands[2] else {
            panic!("no drop-down: {drawn:?}");
        };
        let expected = Rect {
            x: 120.0,
            y: 40.0,
            width: 80.0,
            height: 60.0,
        };
        assert_eq!((menu.rect, menu.opacity), (expected, 0.5));
        assert_eq!(drawn.commands.len(), 4);

        let mut painter = pages.painter(Some(screen.renderer().pictures()));
        painter.paint(frame(TAB, FrameLayer::Popup(None)));
        assert_eq!(pages.composed(&scene, &[], 1.0).commands.len(), 3);
    }

    #[test]
    fn only_a_page_in_its_place_keeps_its_own_size() {
        let Some(mut screen) = screen() else { return };
        let mut pages = PagePictures::default();
        pages.opened(TAB);
        let mut painter = pages.painter(Some(screen.renderer().pictures()));
        painter.paint(frame(TAB, FrameLayer::View));

        let scene = Scene {
            commands: vec![page(TAB)],
        };
        let miniature = pages.composed(&scene, &[], 1.0);
        assert_eq!(miniature.commands, scene.commands);
        let place = SurfacePlacement {
            surface: TAB.0,
            rect: Rect::new(100.0, 10.0, 500.0, 400.0),
            visible: true,
        };
        let drawn = pages.composed(&scene, &[place], 1.0);
        let Some(Command::Picture(page)) = drawn.commands.last() else {
            panic!("no page: {drawn:?}");
        };
        assert_eq!((page.rect.width, page.rect.height), (1.0, 1.0));
    }

    #[test]
    fn a_closed_page_leaves_no_picture_even_if_painted_late() {
        let Some(mut screen) = screen() else { return };
        let mut pages = PagePictures::default();
        pages.opened(TAB);
        let textures = screen.renderer().pictures();
        pages
            .painter(Some(textures))
            .paint(frame(TAB, FrameLayer::View));
        assert!(textures.contains(page_texture(TAB)));
        assert_eq!(pages.take_fresh(), BTreeSet::from([TAB]));

        pages.closing(TAB, Some(textures));
        pages
            .painter(Some(textures))
            .paint(frame(TAB, FrameLayer::View));
        assert!(!textures.contains(page_texture(TAB)));
        assert!(pages.take_fresh().is_empty());
        assert!(pages.any());
        pages.closed(TAB, Some(textures));
        assert!(!pages.any());
    }

    #[test]
    fn only_the_last_pages_hidden_keep_their_picture() {
        let Some(mut screen) = screen() else { return };
        let mut pages = PagePictures::default();
        let textures = screen.renderer().pictures();
        let tabs: Vec<_> = (1..=KEPT as u64 + 1).map(TabId).collect();
        for tab in &tabs {
            pages.opened(*tab);
            pages
                .painter(Some(textures))
                .paint(frame(*tab, FrameLayer::View));
            pages.shown(*tab, false, Some(textures));
        }
        assert!(!textures.contains(page_texture(tabs[0])));
        assert!(
            tabs[1..]
                .iter()
                .all(|tab| textures.contains(page_texture(*tab)))
        );

        pages.shown(tabs[1], true, Some(textures));
        pages.shown(tabs[0], false, Some(textures));
        assert!(textures.contains(page_texture(tabs[1])));
    }
}
