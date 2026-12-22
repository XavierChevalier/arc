// What every shape shares during a frame, and the instance each shape is drawn from.
// Mirrors `records.rs`.

struct Frame {
    size: vec2f,
}

struct Clip {
    // Centre, then half size.
    shape: vec4f,
    radii: vec4f,
}

struct Stop {
    // OKLab, premultiplied by alpha.
    lab: vec4f,
    offset: f32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> clips: array<Clip>;
@group(0) @binding(2) var<storage, read> stops: array<Stop>;
@group(0) @binding(3) var<storage, read> segments: array<vec4f>;
@group(0) @binding(4) var masks: texture_2d<f32>;
@group(0) @binding(5) var emoji: texture_2d<f32>;
@group(0) @binding(6) var atlas_sampler: sampler;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct Shape {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) shape: vec4f,
    @location(1) @interpolate(flat) radii: vec4f,
    @location(2) @interpolate(flat) fill: vec4f,
    @location(3) @interpolate(flat) border: vec4f,
    @location(4) @interpolate(flat) shadow: vec4f,
    @location(5) @interpolate(flat) drop: vec4f,
    @location(6) @interpolate(flat) extra: vec4f,
    @location(7) @interpolate(flat) tags: vec4u,
}

@vertex
fn shape_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4f,
    @location(1) shape: vec4f,
    @location(2) radii: vec4f,
    @location(3) fill: vec4f,
    @location(4) border: vec4f,
    @location(5) shadow: vec4f,
    @location(6) drop: vec4f,
    @location(7) extra: vec4f,
    @location(8) tags: vec4u,
) -> Shape {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    let pixel = mix(bounds.xy, bounds.zw, corner);
    let clip = pixel / frame.size * 2.0 - 1.0;
    var out: Shape;
    out.position = vec4f(clip.x, -clip.y, 0.0, 1.0);
    out.shape = shape;
    out.radii = radii;
    out.fill = fill;
    out.border = border;
    out.shadow = shadow;
    out.drop = drop;
    out.extra = extra;
    out.tags = tags;
    return out;
}
