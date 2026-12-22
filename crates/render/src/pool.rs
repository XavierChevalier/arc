//! Targets drawn aside: opacity groups, blur steps, and the frame itself when it must be read.

use crate::maker::{Maker, TextureSpec};

/// Frames a texture stays available without being used.
const PATIENCE: u32 = 120;

/// A texture that is drawn to, then read.
#[derive(Debug)]
pub(crate) struct Canvas {
    pub view: wgpu::TextureView,
    /// Lets a pass read the texture.
    pub binding: wgpu::BindGroup,
    pub size: [u32; 2],
    format: wgpu::TextureFormat,
    idle: u32,
}

/// Lends canvases, and keeps those given back for the next one who asks for the same size.
#[derive(Debug, Default)]
pub(crate) struct Pool {
    free: Vec<Canvas>,
}

impl Pool {
    pub(crate) fn take(
        &mut self,
        maker: &Maker,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> Canvas {
        let fits = |canvas: &Canvas| canvas.size == size && canvas.format == format;
        if let Some(index) = self.free.iter().position(fits) {
            return self.free.swap_remove(index);
        }
        let texture = maker.texture(&TextureSpec {
            label: "canvas",
            size,
            format,
            levels: 1,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Canvas {
            binding: maker.bind_texture(&view),
            view,
            size,
            format,
            idle: 0,
        }
    }

    pub(crate) fn give_back(&mut self, canvas: Canvas) {
        self.free.push(Canvas { idle: 0, ..canvas });
    }

    /// Frees what nobody asked for in a long time, such as the sizes a window went through.
    pub(crate) fn end_frame(&mut self) {
        self.free.retain_mut(|canvas| {
            canvas.idle += 1;
            canvas.idle <= PATIENCE
        });
    }
}
