// The lens over a control that a finger is moving. Fitted to screenshots of
// iOS 27 taken with a finger held on a tab bar over stripes, ramps and greys.
// Lengths are in points, and the same for lenses of every size.

struct Lens {
    // Quad to draw, in pixels.
    bounds: vec4f,
    target_size: vec2f,
    opacity: f32,
    strength: f32,
    // Window pixels to the lens's own points, relative to its centre.
    inverse: vec4f,
    offset: vec2f,
    half_size: vec2f,
    // 1 when the rim splits light into colours.
    prism: f32,
}

@group(0) @binding(0) var<uniform> lens: Lens;
@group(1) @binding(0) var smooth_sampler: sampler;
@group(1) @binding(1) var picture: texture_2d<f32>;

@vertex
fn pane(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = mix(lens.bounds.xy, lens.bounds.zw, corner) / lens.target_size;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

// From a point to the outline of the capsule; negative inside.
fn distance_to(p: vec2f) -> f32 {
    let straight = max(lens.half_size.x - lens.half_size.y, 0.0);
    // Straight edges start to curve a little before the ends.
    let bend = (abs(p.x) - straight) / (0.35 * lens.half_size.y);
    return length(vec2f(max(abs(p.x) - straight, 0.0), p.y)) - lens.half_size.y * (1.0 - 0.011 * exp(-bend * bend));
}

fn seen(at_px: vec2f) -> vec3f {
    return textureSampleLevel(picture, smooth_sampler, at_px / lens.target_size, 0.0).rgb;
}

@fragment
fn magnify(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = lens.inverse.xy * at.x + lens.inverse.zw * at.y + lens.offset;
    let px = 1.0 / length(lens.inverse.xy);
    let from_edge = distance_to(p);
    let cover = clamp(0.5 - from_edge * px, 0.0, 1.0);
    let straight = max(lens.half_size.x - lens.half_size.y, 0.0);
    let spoke = vec2f(p.x - clamp(p.x, -straight, straight), p.y);
    let normal = spoke / max(length(spoke), 1e-4);
    let depth = max(-from_edge, 0.0);

    // Beneath: a shadow that falls a little below, and a dark outline.
    let fallen = distance_to(p - vec2f(0.0, 7.0));
    let upright = normal.y * normal.y;
    let outline = mix(0.33, 0.2, upright) * clamp((0.45 - abs(from_edge - 0.25)) * 3.0, 0.0, 1.0) * lens.strength;
    let shadow = 0.055 * (1.0 - smoothstep(-2.0, 9.0, fallen)) * lens.strength;
    let shade = max(shadow, outline);
    if cover <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, shade * lens.opacity);
    }

    // The rim shows what is further out, except for its outermost line, which
    // folds back to what is inside.
    let fold = max(1.0 - depth / 1.2, 0.0);
    // Even small lenses leave their middle alone.
    let calm = 1.0 - smoothstep(0.45, 0.9, depth / lens.half_size.y);
    let pull = 4.6 * exp(-pow(depth / 16.0, 1.6)) * smoothstep(1.0, 5.0, depth) * calm - 14.0 * fold * fold;
    let bent = at.xy + normal * pull * px * lens.strength;
    var color = seen(bent);
    // Colours spread along the rim: red one way, blue the other.
    let size = min(lens.half_size.y / 36.0, 1.0);
    let spread = clamp(1.0 - depth / (13.0 * size), 0.0, 1.0) * lens.strength * lens.prism;
    if spread > 0.0 {
        let step = vec2f(normal.y, -normal.x) * 2.0 * size * px;
        let r1 = seen(bent + step);
        let r2 = seen(bent + 2.0 * step);
        let r3 = seen(bent + 3.0 * step);
        let b1 = seen(bent - step);
        let b2 = seen(bent - 2.0 * step);
        let b3 = seen(bent - 3.0 * step);
        let split = vec3f(
            (r1.r + 2.0 * r2.r + 3.0 * r3.r) / 6.0,
            (3.0 * color.g + 2.0 * (r1.g + b1.g) + r2.g + b2.g) / 9.0,
            (b1.b + 2.0 * b2.b + 3.0 * b3.b) / 6.0,
        );
        color = mix(color, split, spread);
    }
    color += (1.0 - color) * 0.09 * (1.0 - lens.prism) * lens.strength;

    // The shadow of the rim on what is below, again a little lower.
    let inner = -distance_to(p - vec2f(0.0, 7.0));
    let lit = mix(1.0, 0.25 + 0.75 * min(depth / 7.0, 1.0), select(0.0, upright, normal.y < 0.0));
    color *= 1.0 - 0.06 * (1.0 - smoothstep(2.0, 12.0, inner)) * lit * lens.strength;
    color = mix(color, vec3f(1.0), 0.25 * upright * clamp(1.0 - (depth - 0.2) / 0.8, 0.0, 1.0) * lens.strength);

    let alpha = cover + shade * (1.0 - cover);
    return vec4f(color * cover, alpha) * lens.opacity;
}
