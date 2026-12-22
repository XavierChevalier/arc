// Colours travel sRGB-encoded and premultiplied, as in the pictures Chromium hands us, so that a
// translucent colour looks the way it was designed. Averages of light (blur, reduction) are the
// exception: they decode first.

fn decode(encoded: vec3f) -> vec3f {
    let low = encoded / 12.92;
    let high = pow((max(encoded, vec3f(0.0)) + 0.055) / 1.055, vec3f(2.4));
    return select(high, low, encoded <= vec3f(0.04045));
}

fn encode(linear: vec3f) -> vec3f {
    let positive = max(linear, vec3f(0.0));
    let low = positive * 12.92;
    let high = 1.055 * pow(positive, vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, positive <= vec3f(0.0031308));
}

fn decode_premultiplied(color: vec4f) -> vec4f {
    if color.a <= 0.0 {
        return vec4f(0.0);
    }
    return vec4f(decode(color.rgb / color.a) * color.a, color.a);
}

fn encode_premultiplied(color: vec4f) -> vec4f {
    if color.a <= 0.0 {
        return vec4f(0.0);
    }
    return vec4f(encode(color.rgb / color.a) * color.a, color.a);
}

fn oklab_to_linear(lab: vec3f) -> vec3f {
    let cone = vec3f(
        lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z,
        lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z,
        lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z,
    );
    let lms = cone * cone * cone;
    return vec3f(
        dot(lms, vec3f(4.0767416621, -3.3077115913, 0.2309699292)),
        dot(lms, vec3f(-1.2684380046, 2.6097574011, -0.3413193965)),
        dot(lms, vec3f(-0.0041960863, -0.7034186147, 1.7076147010)),
    );
}

// `over` in the Porter-Duff sense, both premultiplied.
fn over(top: vec4f, bottom: vec4f) -> vec4f {
    return top + bottom * (1.0 - top.a);
}

// Less than half a step of an 8-bit channel, so flat colours are never altered, spread over a
// low-discrepancy lattice so that no pattern shows. Each channel gets its own phase, which turns
// brightness noise into the much less visible colour noise.
fn dither(color: vec4f, pixel: vec2f) -> vec4f {
    let lattice = dot(floor(pixel), vec2f(0.7548776662, 0.5698402910));
    let phase = fract(vec3f(lattice) + vec3f(0.0, 0.33, 0.67));
    let triangle = abs(phase * 2.0 - 1.0) - 0.5;
    return vec4f(max(color.rgb + triangle * (0.998 / 255.0), vec3f(0.0)), color.a);
}
