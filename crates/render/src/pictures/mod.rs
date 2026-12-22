//! Pages, favicons and images: textures the application fills and the scene names.

mod levels;
mod pixels;

pub use pixels::{Alpha, ChannelOrder, PictureError, PixelRect, Pixels};

use crate::maker::{Maker, TextureSpec, extent};
use crate::pipelines::Pipelines;
use levels::Levels;
use solstice_ui::scene::TextureId;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug)]
struct Entry {
    texture: wgpu::Texture,
    binding: wgpu::BindGroup,
    levels: Levels,
    /// Filled by someone else: it cannot be replaced by a texture with smaller levels.
    is_adopted: bool,
}

impl Entry {
    fn new(maker: &Maker, texture: wgpu::Texture) -> Self {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            binding: maker.bind_texture(&view),
            levels: Levels::new(maker, &texture),
            texture,
            is_adopted: false,
        }
    }

    fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

/// The registry of pictures. Everything in it is premultiplied.
#[derive(Debug)]
pub struct Pictures {
    maker: Rc<Maker>,
    queue: wgpu::Queue,
    entries: HashMap<TextureId, Entry>,
    /// Bytes written since the last time the graphics card was asked to take them.
    waiting: u64,
}

/// More than this and the graphics card takes what was written without waiting for a frame, which
/// may never come. It copies a page while the frame that shows it is prepared.
const LOAD: u64 = 1 << 20;

impl Pictures {
    pub(crate) fn new(maker: Rc<Maker>, queue: wgpu::Queue) -> Self {
        Self {
            maker,
            queue,
            entries: HashMap::new(),
            waiting: 0,
        }
    }

    /// Shows new pixels under `id`. `damage` lists what changed since the last call; it is
    /// ignored when the picture is new or has another size, and an empty list means everything.
    pub fn update(
        &mut self,
        id: TextureId,
        pixels: &Pixels<'_>,
        damage: &[PixelRect],
    ) -> Result<(), PictureError> {
        pixels.check(self.maker.device().limits().max_texture_dimension_2d)?;
        let size = [pixels.width, pixels.height];
        let format = format_of(pixels.order);
        let is_known = self.entries.get(&id).is_some_and(|entry| {
            entry.size() == size && entry.texture.format() == format && !entry.is_adopted
        });
        if is_known && !damage.is_empty() {
            for area in damage {
                if let Some(area) = area.inside(pixels.width, pixels.height) {
                    self.upload(id, pixels, area);
                }
            }
        } else {
            if !is_known {
                let texture = self.maker.texture(&spec(size, format, 1));
                self.entries.insert(id, Entry::new(&self.maker, texture));
            }
            self.upload(id, pixels, pixels.whole());
        }
        if self.waiting >= LOAD {
            self.waiting = 0;
            self.queue.submit([]);
        }
        Ok(())
    }

    /// Shows a texture filled elsewhere on the same device, such as one shared by the engine. It
    /// must be readable by shaders and hold encoded, premultiplied colours.
    pub fn adopt(&mut self, id: TextureId, texture: wgpu::Texture) {
        let mut entry = Entry::new(&self.maker, texture);
        entry.is_adopted = true;
        self.entries.insert(id, entry);
    }

    pub fn remove(&mut self, id: TextureId) {
        self.entries.remove(&id);
    }

    pub fn contains(&self, id: TextureId) -> bool {
        self.entries.contains_key(&id)
    }

    /// Size in pixels.
    pub fn size(&self, id: TextureId) -> Option<[u32; 2]> {
        self.entries.get(&id).map(Entry::size)
    }

    pub(crate) fn binding(&self, id: TextureId) -> Option<&wgpu::BindGroup> {
        self.entries.get(&id).map(|entry| &entry.binding)
    }

    /// Prepares pictures drawn much smaller than they are. Returns the number of passes added.
    pub(crate) fn reduce(
        &mut self,
        ids: &[TextureId],
        pipelines: &mut Pipelines,
        encoder: &mut wgpu::CommandEncoder,
    ) -> u32 {
        let mut passes = 0;
        for id in ids {
            let entry = self.entries.get_mut(id);
            let Some(entry) = entry.filter(|entry| !entry.is_adopted) else {
                continue;
            };
            if entry.levels.is_missing() {
                let (size, format) = (entry.size(), entry.texture.format());
                // Pages are rarely shown small, so the memory is only taken when they are.
                let levels = size[0].max(size[1]).ilog2() + 1;
                let texture = self.maker.texture(&spec(size, format, levels));
                encoder.copy_texture_to_texture(
                    entry.texture.as_image_copy(),
                    texture.as_image_copy(),
                    extent(size),
                );
                *entry = Entry::new(&self.maker, texture);
            }
            let pipeline = pipelines.reduction(self.maker.device(), entry.texture.format());
            passes += entry.levels.refresh(pipeline, encoder);
        }
        passes
    }

    fn upload(&mut self, id: TextureId, pixels: &Pixels<'_>, area: PixelRect) {
        let Some(entry) = self.entries.get_mut(&id) else {
            return;
        };
        let (data, stride) = pixels.rows(area);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &entry.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: area.x,
                    y: area.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
            extent([area.width, area.height]),
        );
        entry.levels.mark_stale();
        self.waiting += u64::from(area.width) * u64::from(area.height) * 4;
    }
}

fn format_of(order: ChannelOrder) -> wgpu::TextureFormat {
    match order {
        ChannelOrder::Bgra => wgpu::TextureFormat::Bgra8Unorm,
        ChannelOrder::Rgba => wgpu::TextureFormat::Rgba8Unorm,
    }
}

fn spec(size: [u32; 2], format: wgpu::TextureFormat, levels: u32) -> TextureSpec {
    TextureSpec {
        label: "picture",
        size,
        format,
        levels,
        usage: wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
    }
}
