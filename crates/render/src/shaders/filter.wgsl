// The enlarging half of the dual filter. `limits` keeps the taps inside the part of the source
// that was painted; `spread` widens the kernel continuously between two depths of the pyramid.
fn enlarge(
    source: texture_2d<f32>,
    source_sampler: sampler,
    pixel: vec2f,
    spread: f32,
    limits: vec4f,
) -> vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    let center = pixel * 0.5;
    let near = 0.5 * spread;
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        // The four diagonals weigh twice as much as the four straight directions.
        let side = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
        let axis = select(vec2f(0.0, side.y), vec2f(side.y, 0.0), (i & 1) == 0);
        let diagonal = clamp(center + side * near, limits.xy, limits.zw);
        let straight = clamp(center + axis * near * 2.0, limits.xy, limits.zw);
        sum += textureSampleLevel(source, source_sampler, diagonal * texel, 0.0) * 2.0;
        sum += textureSampleLevel(source, source_sampler, straight * texel, 0.0);
    }
    return sum / 12.0;
}
