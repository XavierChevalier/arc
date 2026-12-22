// Whole-region passes: steps of the blur, mip levels, and the copy to targets that store light
// rather than encoded colours.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct Region {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) limits: vec4f,
    @location(1) @interpolate(flat) spread: f32,
    @location(2) @interpolate(flat) opacity: f32,
}

@vertex
fn region_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) bounds: vec4f,
    @location(1) limits: vec4f,
    // Size of the target, spread, opacity.
    @location(2) extra: vec4f,
) -> Region {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    let clip = mix(bounds.xy, bounds.zw, corner) / extra.xy * 2.0 - 1.0;
    return Region(vec4f(clip.x, -clip.y, 0.0, 1.0), limits, extra.z, extra.w);
}

@vertex
fn full_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    return vec4f(corner * 4.0 - 1.0, 0.0, 1.0);
}

fn light_at(texel: vec2i, high: vec2i) -> vec4f {
    return decode_premultiplied(textureLoad(source, clamp(texel, vec2i(0), high), 0));
}

// Average of the light of the two-by-two block under a pixel half the resolution.
fn half_light(pixel: vec2f) -> vec4f {
    let high = vec2i(textureDimensions(source)) - 1;
    let block = vec2i(floor(pixel)) * 2;
    return 0.25 * (light_at(block, high) + light_at(block + vec2i(1, 0), high)
        + light_at(block + vec2i(0, 1), high) + light_at(block + vec2i(1, 1), high));
}

@fragment
fn gather_fragment(in: Region) -> @location(0) vec4f {
    return half_light(in.position.xy) * in.opacity;
}

@fragment
fn mip_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return encode_premultiplied(half_light(position.xy));
}

@fragment
fn reduce_fragment(in: Region) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    let center = in.position.xy * 2.0;
    var sum = textureSampleLevel(source, source_sampler, center * texel, 0.0) * 4.0;
    for (var i = 0; i < 4; i++) {
        let side = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
        let at = clamp(center + side * in.spread, in.limits.xy, in.limits.zw);
        sum += textureSampleLevel(source, source_sampler, at * texel, 0.0);
    }
    return sum / 8.0;
}

@fragment
fn enlarge_fragment(in: Region) -> @location(0) vec4f {
    return enlarge(source, source_sampler, in.position.xy, in.spread, in.limits);
}

@fragment
fn copy_encoded_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return textureLoad(source, vec2i(position.xy), 0);
}

@fragment
fn copy_light_fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return decode_premultiplied(textureLoad(source, vec2i(position.xy), 0));
}
