//! Memory layouts shared with the shaders. Mirrors `shaders/frame.wgsl` and `shaders/passes.wgsl`.

use bytemuck::{Pod, Zeroable};
use solstice_ui::scene::Color;

/// What the fragment shader draws for an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Kind {
    Quad = 0,
    Mask = 1,
    Emoji = 2,
    Picture = 3,
    Stroke = 4,
    Backdrop = 5,
    Grain = 6,
    Group = 7,
}

/// One shape. Fields are shared between kinds: the comments give their usual role.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct Instance {
    /// Pixels to shade: left, top, right, bottom.
    pub bounds: [f32; 4],
    /// Centre, then half size. For sprites, the top left corner.
    pub shape: [f32; 4],
    /// Corner radii. For sprites, the first texel, then texels per pixel.
    pub radii: [f32; 4],
    /// Premultiplied colour, or the axis of a gradient, or the mapping of a picture.
    pub fill: [f32; 4],
    pub border: [f32; 4],
    pub shadow: [f32; 4],
    /// Offset, spread and sigma of the shadow.
    pub drop: [f32; 4],
    /// Border width and opacity, or whatever the kind needs.
    pub extra: [f32; 4],
    /// Kind and number of clips, first clip, first data record, number of data records.
    pub tags: [u32; 4],
}

impl Instance {
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
            5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Uint32x4,
        ],
    };

    pub(crate) fn new(kind: Kind, bounds: [f32; 4]) -> Self {
        Self {
            bounds,
            tags: [kind as u32, 0, 0, 0],
            ..Self::default()
        }
    }

    pub(crate) fn clipped_by(mut self, clips: ClipRange) -> Self {
        self.tags[0] |= clips.count << 8;
        self.tags[1] = clips.first;
        self
    }
}

/// Consecutive clip records that apply to an instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ClipRange {
    pub first: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct ClipRecord {
    pub shape: [f32; 4],
    pub radii: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct StopRecord {
    pub lab: [f32; 4],
    pub offset: f32,
    pub unused: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct FrameRecord {
    pub size: [f32; 2],
    pub unused: [f32; 2],
}

/// A pass over part of a texture.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct RegionRecord {
    /// Pixels to write: left, top, right, bottom.
    pub bounds: [f32; 4],
    /// Texels that may be read, from centre to centre.
    pub limits: [f32; 4],
    /// Width and height of the target, spread of the kernel, opacity of the source.
    pub extra: [f32; 4],
}

impl RegionRecord {
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
    };
}

pub(crate) fn premultiplied(color: Color) -> [f32; 4] {
    let Color { r, g, b, a } = color;
    [r * a, g * a, b * a, a]
}

/// Perceived brightness of a colour, from its encoded components.
pub(crate) fn luma(color: Color) -> f32 {
    0.299 * color.r + 0.587 * color.g + 0.114 * color.b
}
