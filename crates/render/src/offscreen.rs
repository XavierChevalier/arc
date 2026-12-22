//! Rendering to memory: golden images, captures, thumbnails.

use crate::glyphs::GlyphSource;
use crate::gpu::{AdapterChoice, Gpu, GpuError};
use crate::maker::extent;
use crate::renderer::{FrameStats, RenderError, Renderer, Target};
use solstice_ui::scene::Scene;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Rows of a buffer filled from a texture start at multiples of this.
const ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// A picture in memory: straight RGBA, rows touching.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// A renderer without a window.
#[derive(Debug)]
pub struct Offscreen {
    gpu: Gpu,
    renderer: Renderer,
    stats: FrameStats,
}

impl Offscreen {
    pub fn new(choice: AdapterChoice) -> Result<Self, GpuError> {
        Ok(Self::on(&Gpu::headless(choice)?))
    }

    /// Draws on a device that may also serve windows.
    pub fn on(gpu: &Gpu) -> Self {
        Self {
            renderer: Renderer::new(gpu, FORMAT),
            gpu: gpu.clone(),
            stats: FrameStats::default(),
        }
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn renderer(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// Cost of the last frame drawn.
    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    /// Draws a scene on an image of `size` physical pixels, and waits for it.
    pub fn draw(
        &mut self,
        scene: &Scene,
        size: [u32; 2],
        scale: f32,
        glyphs: &mut dyn GlyphSource,
    ) -> Result<Image, RenderError> {
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let target = Target {
            view: &view,
            size,
            scale,
        };
        self.stats = self.renderer.render(scene, &target, glyphs)?;
        let mut data = read(&self.gpu, &texture)?;
        unpremultiply(&mut data);
        Ok(Image {
            width: size[0],
            height: size[1],
            data,
        })
    }
}

/// Copies a texture to memory, blocking until the graphics card is done.
fn read(gpu: &Gpu, texture: &wgpu::Texture) -> Result<Vec<u8>, RenderError> {
    let row = texture.width() * 4;
    let stride = row.next_multiple_of(ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(stride) * u64::from(texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder =
        (gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let failed = |error: &dyn std::fmt::Display| RenderError::Device(error.to_string());
    buffer.map_async(wgpu::MapMode::Read, .., |_| {});
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| failed(&error))?;
    let mapped = buffer
        .get_mapped_range(..)
        .map_err(|error| failed(&error))?;
    let mut data = Vec::with_capacity(row as usize * texture.height() as usize);
    for line in mapped.chunks_exact(stride as usize) {
        data.extend_from_slice(&line[..row as usize]);
    }
    Ok(data)
}

fn unpremultiply(data: &mut [u8]) {
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_pixels_are_left_alone_and_others_recover_their_colour() {
        let mut data = vec![10, 20, 30, 255, 64, 32, 0, 128, 0, 0, 0, 0];
        unpremultiply(&mut data);
        assert_eq!(data, [10, 20, 30, 255, 128, 64, 0, 128, 0, 0, 0, 0]);
    }
}
