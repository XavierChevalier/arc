// The one fragment shader of the display list. A single pipeline for every primitive lets text,
// icons and rectangles share a draw call in painting order.

const QUAD = 0u;
const MASK = 1u;
const EMOJI = 2u;
const PICTURE = 3u;
const STROKE = 4u;
const BACKDROP = 5u;
const GRAIN = 6u;
const GROUP = 7u;

fn kind_of(in: Shape) -> u32 {
    return in.tags.x & 0xffu;
}

fn clip_coverage(in: Shape, pixel: vec2f) -> f32 {
    var coverage = 1.0;
    let count = (in.tags.x >> 8u) & 0xffu;
    for (var i = 0u; i < count; i++) {
        let clip = clips[in.tags.y + i];
        // The smallest, not the product: a child that fills its clip shares its edge.
        coverage = min(coverage, rounded_coverage(pixel, clip.shape, clip.radii));
    }
    return coverage;
}

fn gradient(in: Shape, pixel: vec2f) -> vec4f {
    let first = in.tags.z;
    let last = first + in.tags.w - 1u;
    let t = dot(pixel - in.fill.xy, in.fill.zw);
    var lab = stops[first].lab;
    for (var i = first; i < last; i++) {
        let from_stop = stops[i];
        let to_stop = stops[i + 1u];
        if t >= from_stop.offset {
            let span = max(to_stop.offset - from_stop.offset, 1e-5);
            lab = mix(from_stop.lab, to_stop.lab, saturate((t - from_stop.offset) / span));
        }
    }
    if lab.a <= 0.0 {
        return vec4f(0.0);
    }
    return vec4f(encode(oklab_to_linear(lab.xyz / lab.a)) * lab.a, lab.a);
}

fn quad(in: Shape, pixel: vec2f, clip: f32) -> vec4f {
    let is_gradient = in.tags.w > 0u;
    let sigma = in.drop.w;
    let outer = min(rounded_coverage(pixel, in.shape, in.radii), clip);
    var color = vec4f(0.0);
    if outer > 0.0 {
        var paint = in.fill;
        if is_gradient {
            paint = gradient(in, pixel);
        }
        let width = in.extra.x;
        color = paint * outer;
        if width > 0.0 {
            let hole = vec4f(in.shape.xy, in.shape.zw - width);
            let inner = min(rounded_coverage(pixel, hole, max(in.radii - width, vec4f(0.0))), outer);
            color = paint * inner + over(in.border, paint) * (outer - inner);
        }
    }
    if sigma > 0.0 && outer < clip {
        let spread = in.drop.z;
        let caster = vec4f(in.shape.xy + in.drop.xy, max(in.shape.zw + spread, vec2f(0.0)));
        let radii = select(vec4f(0.0), max(in.radii + spread, vec4f(0.0)), in.radii > vec4f(0.0));
        // The shape and its shadow share the pixel in one go: painting them one after the other
        // would leave a light line between the two.
        color += in.shadow * shadow_coverage(pixel, caster, radii, sigma) * (clip - outer);
    }
    color *= in.extra.y;
    if (is_gradient || sigma > 0.0) && color.a > 0.0 {
        return dither(color, pixel);
    }
    return color;
}

// Blending encoded values thins light text on dark and thickens dark text on light. Assuming that
// a text sits on its opposite, this finds the coverage that restores most of the intended weight.
fn text_coverage(mask: f32, luma: f32) -> f32 {
    let ground = 1.0 - luma;
    let contrast = luma - ground;
    if abs(contrast) < 0.02 {
        return mask;
    }
    let gamma = mix(1.12, 1.5, luma);
    let mixed = pow(mix(pow(ground, gamma), pow(luma, gamma), mask), 1.0 / gamma);
    return saturate((mixed - ground) / contrast);
}

fn sprite(in: Shape, pixel: vec2f, sheet: texture_2d<f32>) -> vec4f {
    let texel = in.radii.xy + (pixel - in.shape.xy) * in.radii.z;
    return textureSampleLevel(sheet, atlas_sampler, texel / vec2f(textureDimensions(sheet)), 0.0);
}

fn picture_sample(in: Shape, pixel: vec2f, lod: f32) -> vec4f {
    let uv = in.fill.xy + pixel * in.fill.zw;
    return textureSampleLevel(picture, picture_sampler, clamp(uv, in.border.xy, in.border.zw), lod);
}

fn picture_color(in: Shape, pixel: vec2f) -> vec4f {
    let lod = in.extra.y;
    if lod <= 0.0 {
        return picture_sample(in, pixel, 0.0);
    }
    // Four taps on a rotated grid, one level finer than the reduction asks for: sharper than plain
    // trilinear filtering, and still free of shimmer. Light is averaged, not encoded values, as in
    // the levels themselves: fine patterns would darken otherwise.
    let finer = max(lod - 1.0, 0.0);
    var tap = vec2f(0.125, 0.375);
    var light = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        light += decode_premultiplied(picture_sample(in, pixel + tap, finer));
        tap = vec2f(-tap.y, tap.x);
    }
    return encode_premultiplied(light * 0.25);
}

fn stroke_coverage(in: Shape, pixel: vec2f) -> f32 {
    var distance = NOWHERE;
    for (var i = 0u; i < in.tags.w; i++) {
        distance = min(distance, segment_distance(pixel, segments[in.tags.z + i]));
    }
    return saturate(0.5 + in.extra.x - distance);
}

// The last enlargement of the blur happens here, at full resolution.
fn backdrop(in: Shape, pixel: vec2f) -> vec4f {
    let blurred = enlarge(picture, picture_sampler, pixel, in.extra.x, in.fill);
    return dither(encode_premultiplied(blurred), pixel);
}

fn scramble(cell: vec2i) -> f32 {
    var bits = bitcast<vec2u>(cell) * vec2u(0x9e3779b1u, 0x85ebca77u);
    bits = bits ^ (bits.yx >> vec2u(15u));
    var hash = bits.x * 0xc2b2ae3du + bits.y;
    hash = (hash ^ (hash >> 13u)) * 0x27d4eb2fu;
    hash = hash ^ (hash >> 16u);
    return f32(hash >> 8u) / 16777215.0;
}

// Noise minus its surroundings: only fine texture is left, no clouds. It is anchored to the
// surface, so it neither flickers in time nor swims when the surface moves.
fn grain(in: Shape, pixel: vec2f) -> vec4f {
    let cell = vec2i(floor((pixel - in.fill.xy) / in.extra.z));
    let around = scramble(cell + vec2i(1, 0)) + scramble(cell - vec2i(1, 0))
        + scramble(cell + vec2i(0, 1)) + scramble(cell - vec2i(0, 1));
    let noise = scramble(cell) - 0.2 * around - 0.1;
    let alpha = abs(noise) * in.extra.y;
    return vec4f(vec3f(select(0.0, alpha, noise > 0.0)), alpha);
}

@fragment
fn shape_fragment(in: Shape) -> @location(0) vec4f {
    let pixel = in.position.xy;
    let clip = clip_coverage(in, pixel);
    if clip <= 0.0 {
        return vec4f(0.0);
    }
    switch kind_of(in) {
        case QUAD: {
            return quad(in, pixel, clip);
        }
        case MASK: {
            return in.fill * (text_coverage(sprite(in, pixel, masks).r, in.extra.x) * clip);
        }
        case EMOJI: {
            return sprite(in, pixel, emoji) * (in.extra.y * clip);
        }
        case PICTURE: {
            let shape = min(rounded_coverage(pixel, in.shape, in.radii), clip);
            return picture_color(in, pixel) * (in.extra.x * shape);
        }
        case STROKE: {
            return in.fill * min(stroke_coverage(in, pixel), clip);
        }
        case BACKDROP: {
            let shape = min(rounded_coverage(pixel, in.shape, in.radii), clip);
            return backdrop(in, pixel) * (in.extra.y * shape);
        }
        case GRAIN: {
            let shape = min(rounded_coverage(pixel, in.shape, in.radii), clip);
            return grain(in, pixel) * shape;
        }
        case GROUP: {
            return textureLoad(picture, vec2i(pixel), 0) * (in.extra.x * clip);
        }
        default: {
            return vec4f(0.0);
        }
    }
}
