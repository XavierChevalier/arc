// Coverage of shapes. All distances are in physical pixels, so edges are one pixel soft at any
// scale.

const NOWHERE = 1e6;

fn corner_distance(from_center: vec2f, half: vec2f, toward: vec2f, radius: f32, outside: f32) -> f32 {
    let past = from_center * toward - (half - radius);
    if past.x > 0.0 && past.y > 0.0 {
        return length(past) - radius;
    }
    return outside;
}

// Signed distance to a rectangle with four radii: top left, top right, bottom right, bottom left.
// Each corner is handled where its circle actually is, so one radius may exceed half the side.
fn rounded_distance(pixel: vec2f, shape: vec4f, radii: vec4f) -> f32 {
    let p = pixel - shape.xy;
    let edge = abs(p) - shape.zw;
    var distance = length(max(edge, vec2f(0.0))) + min(max(edge.x, edge.y), 0.0);
    distance = corner_distance(p, shape.zw, vec2f(-1.0, -1.0), radii.x, distance);
    distance = corner_distance(p, shape.zw, vec2f(1.0, -1.0), radii.y, distance);
    distance = corner_distance(p, shape.zw, vec2f(1.0, 1.0), radii.z, distance);
    distance = corner_distance(p, shape.zw, vec2f(-1.0, 1.0), radii.w, distance);
    return distance;
}

// Exact share of the pixel inside the rectangle: right for hairlines and square corners, where a
// distance is not.
fn box_coverage(pixel: vec2f, shape: vec4f) -> f32 {
    let low = max(pixel - 0.5, shape.xy - shape.zw);
    let high = min(pixel + 0.5, shape.xy + shape.zw);
    let side = max(high - low, vec2f(0.0));
    return side.x * side.y;
}

fn rounded_coverage(pixel: vec2f, shape: vec4f, radii: vec4f) -> f32 {
    let round = saturate(0.5 - rounded_distance(pixel, shape, radii));
    return min(round, box_coverage(pixel, shape));
}

fn segment_distance(pixel: vec2f, segment: vec4f) -> f32 {
    let along = segment.zw - segment.xy;
    let from_start = pixel - segment.xy;
    let t = saturate(dot(from_start, along) / max(dot(along, along), 1e-6));
    return length(from_start - along * t);
}

// Share of a unit Gaussian left of `x`. The error stays below a tenth of an 8-bit step.
fn gaussian_share(x: vec2f) -> vec2f {
    let a = abs(x) * 0.70710678;
    let series = 1.0 + a * (0.278393 + a * (0.230389 + a * (0.000972 + a * 0.078108)));
    let squared = series * series;
    let tail = 0.5 / (squared * squared);
    return select(tail, 1.0 - tail, x > vec2f(0.0));
}

// How far the curve of a corner eats into the row at height `y`.
fn corner_inset(y: f32, half: vec2f, radii: vec4f) -> vec2f {
    let radius = select(radii.wz, radii.xy, y < 0.0);
    let into = max(abs(y) - (half.y - radius), vec2f(0.0));
    return radius - sqrt(max(radius * radius - into * into, vec2f(0.0)));
}

const SHADOW_ROWS = 10;

// A rounded rectangle convolved with a Gaussian. Rows are weighted by the exact share of the
// Gaussian they receive, so only the curve of the corners is approximated: straight sides are
// exact, whatever the number of rows.
fn shadow_coverage(pixel: vec2f, shape: vec4f, radii: vec4f, sigma: f32) -> f32 {
    let p = pixel - shape.xy;
    let half = shape.zw;
    let low = max(-half.y, p.y - 3.0 * sigma);
    let high = min(half.y, p.y + 3.0 * sigma);
    if low >= high {
        return 0.0;
    }
    let step = (high - low) / f32(SHADOW_ROWS);
    var total = 0.0;
    var above = gaussian_share(vec2f((low - p.y) / sigma)).x;
    for (var row = 0; row < SHADOW_ROWS; row++) {
        let top = low + step * f32(row);
        let below = gaussian_share(vec2f((top + step - p.y) / sigma)).x;
        let inset = corner_inset(top + step * 0.5, half, radii);
        let sides = gaussian_share(vec2f(half.x - inset.y - p.x, inset.x - half.x - p.x) / sigma);
        total += (below - above) * max(sides.x - sides.y, 0.0);
        above = below;
    }
    return total;
}
