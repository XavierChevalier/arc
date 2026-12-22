//! Textures holding many small bitmaps, so that a page of text is one draw.

mod sheet;
mod shelves;

pub(crate) use sheet::{Bitmap, SheetTexture};

use crate::glyphs::{GlyphContent, GlyphSource};
use crate::icons;
use crate::maker::Maker;
use crate::plan::{Assets, Sheet, Sprite};
use cosmic_text::CacheKey;
use shelves::ShelfId;
use solstice_ui::scene::TextureId;
use std::collections::HashMap;

/// Bitmaps unused for this many frames give their place up before an atlas grows.
const IDLE_FRAMES: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Glyph(CacheKey),
    Icon(&'static str, [u32; 2]),
}

/// A bitmap on its shelf, or nothing for what has no visible shape, such as a space.
type Entry = Option<(ShelfId, Sprite)>;

/// Glyphs and icons, rasterised on demand and kept while they are used.
#[derive(Debug)]
pub(crate) struct Sprites {
    masks: SheetTexture,
    emoji: SheetTexture,
    entries: HashMap<Key, Entry>,
    frame: u64,
}

impl Sprites {
    pub(crate) fn new(maker: &Maker) -> Self {
        Self {
            masks: SheetTexture::new(maker, wgpu::TextureFormat::R8Unorm, 1024),
            emoji: SheetTexture::new(maker, wgpu::TextureFormat::Rgba8Unorm, 512),
            entries: HashMap::new(),
            frame: 0,
        }
    }

    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
    }

    pub(crate) fn mask_view(&self) -> &wgpu::TextureView {
        self.masks.view()
    }

    pub(crate) fn emoji_view(&self) -> &wgpu::TextureView {
        self.emoji.view()
    }

    /// Changes whenever a texture is replaced by a larger one.
    pub(crate) fn generation(&self) -> u32 {
        self.masks.generation() + self.emoji.generation()
    }

    fn get(
        &mut self,
        key: Key,
        gpu: (&Maker, &wgpu::Queue),
        rasterise: impl FnOnce() -> Option<(Sheet, [i32; 2], Bitmap)>,
    ) -> Option<Sprite> {
        if let Some(entry) = self.entries.get(&key) {
            let ((shelf, sprite), frame) = ((*entry)?, self.frame);
            self.sheet(sprite.sheet).touch(shelf, frame);
            return Some(sprite);
        }
        let Some((sheet, offset, bitmap)) = rasterise() else {
            self.entries.insert(key, None);
            return None;
        };
        // Without room, nothing is remembered: there may be some at the next frame.
        let (shelf, texel) = self.store(sheet, &bitmap, gpu)?;
        let sprite = Sprite {
            sheet,
            texel,
            size: bitmap.size,
            offset,
        };
        self.entries.insert(key, Some((shelf, sprite)));
        Some(sprite)
    }

    /// Finds room for a bitmap: in what is free, then in what is idle, then in a larger texture,
    /// and at last in anything this frame does not use.
    fn store(
        &mut self,
        sheet: Sheet,
        bitmap: &Bitmap,
        (maker, queue): (&Maker, &wgpu::Queue),
    ) -> Option<(ShelfId, [u32; 2])> {
        let frame = self.frame;
        if let Some(place) = self.sheet(sheet).store(bitmap, frame, queue) {
            return Some(place);
        }
        self.evict(sheet, frame.saturating_sub(IDLE_FRAMES));
        if let Some(place) = self.sheet(sheet).store(bitmap, frame, queue) {
            return Some(place);
        }
        while self.sheet(sheet).grow(maker, queue) {
            if let Some(place) = self.sheet(sheet).store(bitmap, frame, queue) {
                return Some(place);
            }
        }
        self.evict(sheet, frame);
        self.sheet(sheet).store(bitmap, frame, queue)
    }

    fn evict(&mut self, sheet: Sheet, before: u64) {
        let freed = self.sheet(sheet).evict(before);
        if !freed.is_empty() {
            self.entries.retain(|_, entry| {
                entry.is_none_or(|(shelf, sprite)| sprite.sheet != sheet || !freed.contains(&shelf))
            });
        }
    }

    fn sheet(&mut self, sheet: Sheet) -> &mut SheetTexture {
        match sheet {
            Sheet::Mask => &mut self.masks,
            Sheet::Emoji => &mut self.emoji,
        }
    }
}

/// The resources of the renderer, as planning sees them.
pub(crate) struct LiveAssets<'a> {
    pub sprites: &'a mut Sprites,
    pub glyphs: &'a mut dyn GlyphSource,
    pub maker: &'a Maker,
    pub queue: &'a wgpu::Queue,
    pub picture_size: &'a dyn Fn(TextureId) -> Option<[u32; 2]>,
}

impl Assets for LiveAssets<'_> {
    fn glyph(&mut self, key: CacheKey) -> Option<Sprite> {
        let glyphs = &mut *self.glyphs;
        let gpu = (self.maker, self.queue);
        self.sprites.get(Key::Glyph(key), gpu, || {
            let image = glyphs.rasterise(key)?;
            let sheet = match image.content {
                GlyphContent::Mask => Sheet::Mask,
                GlyphContent::Color => Sheet::Emoji,
            };
            let bitmap = Bitmap::new([image.width, image.height], image.data)?;
            Some((sheet, [image.left, -image.top], bitmap))
        })
    }

    fn icon(&mut self, name: &'static str, size: [u32; 2]) -> Option<Sprite> {
        let gpu = (self.maker, self.queue);
        self.sprites.get(Key::Icon(name, size), gpu, || {
            let bitmap = Bitmap::new(size, icons::mask(name, size)?)?;
            Some((Sheet::Mask, [0, 0], bitmap))
        })
    }

    fn picture(&self, id: TextureId) -> Option<[u32; 2]> {
        (self.picture_size)(id)
    }
}
