use super::shelves::{ShelfId, Shelves};
use crate::maker::{Maker, TextureSpec, extent};

/// Transparent texels kept around each bitmap, so that smooth sampling never reads a neighbour.
const MARGIN: u32 = 1;

const LARGEST: u32 = 4096;

/// Pixels ready for upload, without padding between rows.
#[derive(Debug)]
pub(crate) struct Bitmap {
    pub size: [u32; 2],
    data: Vec<u8>,
}

impl Bitmap {
    /// `None` when there is nothing to show or the data does not match the size.
    pub(crate) fn new(size: [u32; 2], data: Vec<u8>) -> Option<Self> {
        let pixels = size[0] as usize * size[1] as usize;
        let is_whole = pixels > 0 && data.len() >= pixels && data.len().is_multiple_of(pixels);
        is_whole.then_some(Self { size, data })
    }

    /// The bitmap with its transparent margin, which also erases what the place held before.
    fn with_margin(&self) -> ([u32; 2], Vec<u8>) {
        let [width, height] = self.size.map(|side| side as usize);
        let texel = self.data.len() / (width * height);
        let margin = MARGIN as usize;
        let row = (width + 2 * margin) * texel;
        let mut padded = vec![0; row * (height + 2 * margin)];
        for (y, line) in self.data.chunks_exact(width * texel).enumerate() {
            let start = (y + margin) * row + margin * texel;
            padded[start..start + line.len()].copy_from_slice(line);
        }
        (self.size.map(|side| side + 2 * MARGIN), padded)
    }
}

/// An atlas: a texture and the map of its free space.
#[derive(Debug)]
pub(crate) struct SheetTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    shelves: Shelves,
    largest: u32,
    generation: u32,
}

impl SheetTexture {
    pub(crate) fn new(maker: &Maker, format: wgpu::TextureFormat, side: u32) -> Self {
        let largest = LARGEST.min(maker.device().limits().max_texture_dimension_2d);
        let size = [side.min(largest); 2];
        let texture = create(maker, format, size);
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            shelves: Shelves::new(size),
            largest,
            generation: 0,
        }
    }

    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub(crate) fn generation(&self) -> u32 {
        self.generation
    }

    pub(crate) fn touch(&mut self, shelf: ShelfId, frame: u64) {
        self.shelves.touch(shelf, frame);
    }

    pub(crate) fn evict(&mut self, before: u64) -> Vec<ShelfId> {
        self.shelves.evict(before)
    }

    /// Uploads a bitmap if there is room, and returns its shelf and first texel.
    pub(crate) fn store(
        &mut self,
        bitmap: &Bitmap,
        frame: u64,
        queue: &wgpu::Queue,
    ) -> Option<(ShelfId, [u32; 2])> {
        let slot = self
            .shelves
            .allocate(bitmap.size.map(|side| side + 2 * MARGIN), frame)?;
        let (size, data) = bitmap.with_margin();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: slot.x,
                    y: slot.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(data.len() as u32 / size[1]),
                rows_per_image: None,
            },
            extent(size),
        );
        Some((slot.shelf, [slot.x + MARGIN, slot.y + MARGIN]))
    }

    /// Doubles the shorter side, keeping every bitmap where it is. Returns whether it could.
    pub(crate) fn grow(&mut self, maker: &Maker, queue: &wgpu::Queue) -> bool {
        let old = self.shelves.size();
        let [width, height] = old;
        let size = if height <= width {
            [width, (height * 2).min(self.largest)]
        } else {
            [(width * 2).min(self.largest), height]
        };
        if size == old {
            return false;
        }
        let texture = create(maker, self.texture.format(), size);
        let mut encoder = maker
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            texture.as_image_copy(),
            extent(old),
        );
        // Submitted at once: uploads to come must land after the copy, not under it.
        queue.submit([encoder.finish()]);
        self.view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.texture = texture;
        self.shelves.grow(size);
        self.generation += 1;
        true
    }
}

fn create(maker: &Maker, format: wgpu::TextureFormat, size: [u32; 2]) -> wgpu::Texture {
    maker.texture(&TextureSpec {
        label: "atlas",
        size,
        format,
        levels: 1,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bitmap_is_surrounded_by_transparent_texels() {
        let bitmap = Bitmap::new([2, 1], vec![7, 8]).unwrap();
        let (size, data) = bitmap.with_margin();
        assert_eq!(size, [4, 3]);
        assert_eq!(data, [0, 0, 0, 0, 0, 7, 8, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn empty_or_truncated_bitmaps_are_refused() {
        assert!(Bitmap::new([0, 4], Vec::new()).is_none());
        assert!(Bitmap::new([2, 2], vec![0; 3]).is_none());
    }
}
