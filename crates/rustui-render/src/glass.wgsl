// Liquid Glass. The constants were fitted to screenshots of iOS 27: colours
// from glass over known greys, and refraction from glass over a gradient that
// encodes position. Lengths are in points unless a name ends in `_px`.

struct Shape {
    // Window pixels to the shape's own points, relative to its centre.
    inverse: vec4f,
    offset: vec2f,
    half_size: vec2f,
    // Corner reach, corner exponent, glow, unused.
    corner: vec4f,
    glow_at: vec2f,
    unused: vec2f,
    tint: vec4f,
}

struct Layer {
    // Quad to draw, in pixels.
    bounds: vec4f,
    // Target size in pixels, pixels to the point, number of shapes.
    target_size: vec2f,
    scale: f32,
    count: f32,
    // Merging distance, clarity, refraction, shadow.
    look: vec4f,
    // Opacity, tone, which sharp texture to use, unused.
    more: vec4f,
    shapes: array<Shape, 8>,
}

@group(0) @binding(0) var<uniform> layer: Layer;
@group(1) @binding(0) var smooth_sampler: sampler;
@group(1) @binding(1) var half_blur: texture_2d<f32>;
@group(1) @binding(2) var quarter_blur: texture_2d<f32>;
@group(1) @binding(3) var soft_blur: texture_2d<f32>;
@group(1) @binding(4) var wide_blur: texture_2d<f32>;

@vertex
fn pane(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = mix(layer.bounds.xy, layer.bounds.zw, corner) / layer.target_size;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

struct Field {
    // Signed distance to the merged outline; negative inside.
    distance: f32,
    // Half the height of the shape here, which sets how strongly it bends light.
    thickness: f32,
    tint: vec4f,
    glow: f32,
}

fn shape_distance(s: Shape, p_px: vec2f) -> f32 {
    let p = s.inverse.xy * p_px.x + s.inverse.zw * p_px.y + s.offset;
    let q = abs(p) - s.half_size + s.corner.x;
    let outside = max(q, vec2f(0.0));
    let n = s.corner.y;
    // Exponents above 2 give iOS's continuous corners.
    let reach = pow(pow(outside.x, n) + pow(outside.y, n), 1.0 / n);
    return reach + min(max(q.x, q.y), 0.0) - s.corner.x;
}

fn merged_distance(p_px: vec2f) -> f32 {
    var d = 1e6;
    let k = layer.look.x;
    for (var i = 0; i < i32(layer.count); i++) {
        let next = shape_distance(layer.shapes[i], p_px);
        let h = max(k - abs(d - next), 0.0) / max(k, 1e-4);
        d = min(d, next) - h * h * k * 0.25;
    }
    return d;
}

fn field(p_px: vec2f) -> Field {
    var f = Field(1e6, 0.0, vec4f(0.0), 0.0);
    let k = layer.look.x;
    var total = 0.0;
    for (var i = 0; i < i32(layer.count); i++) {
        let s = layer.shapes[i];
        let next = shape_distance(s, p_px);
        let h = max(k - abs(f.distance - next), 0.0) / max(k, 1e-4);
        f.distance = min(f.distance, next) - h * h * k * 0.25;
        // Properties cross-fade between shapes that are merging.
        let w = exp(-max(next, -8.0) / 3.0) + 1e-6;
        total += w;
        f.thickness += w * min(s.half_size.x, s.half_size.y);
        f.tint += w * vec4f(s.tint.rgb * s.tint.a, s.tint.a);
        let p = s.inverse.xy * p_px.x + s.inverse.zw * p_px.y + s.offset;
        let away = p - s.glow_at;
        f.glow = max(f.glow, s.corner.z * exp(-dot(away, away) / 2600.0));
    }
    f.thickness /= total;
    f.tint /= total;
    return f;
}

fn luminance(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn toned(c: vec3f) -> vec3f {
    let y = luminance(c);
    let chroma = c - y;
    let tone = layer.more.y;
    // Large panes are more opaque.
    let large = max(layer.more.z - 0.8, 0.0) / 1.2;
    if tone < 0.5 {
        return 0.5216 + 0.04 * large + 0.475 * y + 0.931 * chroma;
    }
    if tone < 1.5 {
        return (0.1255 + y - 0.4 * y * y + (1.3 - 0.4 * y) * chroma) * (1.0 - 0.145 * large);
    }
    if tone > 2.5 {
        return 0.09 + 0.91 * c;
    }
    return 0.1255 + 0.953 * y + 1.058 * chroma;
}

fn tinted(base: vec3f, behind: vec3f, tint: vec4f) -> vec3f {
    if tint.a < 0.001 {
        return base;
    }
    let color = tint.rgb / tint.a;
    let y = luminance(clamp(behind, vec3f(0.0), vec3f(1.0)));
    var stained = color * (0.808 + 0.192 * y);
    if layer.more.y > 0.5 {
        stained = mix(color, vec3f(0.84), 0.14 * y);
    }
    return mix(base, stained, tint.a);
}

@fragment
fn glass(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = at.xy;
    let px = layer.scale;
    let f = field(p);
    let e = 0.75;
    let slope = vec2f(
        merged_distance(p + vec2f(e, 0.0)) - merged_distance(p - vec2f(e, 0.0)),
        merged_distance(p + vec2f(0.0, e)) - merged_distance(p - vec2f(0.0, e)),
    ) / (2.0 * e);
    let steep = max(length(slope), 1e-5);
    let normal = slope / steep;
    // Distance to the outline in pixels, whatever the shape's scale.
    let d_px = f.distance / steep;
    let cover = clamp(0.5 - d_px, 0.0, 1.0);
    let dark = layer.more.y > 0.5 && layer.more.y < 1.5;

    // Beneath the glass: a soft shadow and a hairline where it meets the page.
    let below = merged_distance(p - vec2f(0.0, 5.0 * px));
    let spread = clamp(f.thickness * 0.3, 8.0, 28.0);
    let fall = clamp(1.0 - below / spread, 0.0, 1.0);
    var shade = layer.look.w * fall * fall * (3.0 - 2.0 * fall) * 0.5;
    let hairline = clamp(1.0 - abs(d_px - 0.5), 0.0, 1.0);
    let side = normal.x * normal.x;
    shade = max(shade, hairline * mix(select(0.13, 0.0, dark), 0.4, side * sqrt(side)) * min(layer.look.w * 100.0, 1.0));
    if cover <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, shade * layer.more.x);
    }

    // The rim pulls the picture in from towards the middle.
    let depth = max(-d_px / px, 0.0);
    let reach = min(19.0, 0.65 * f.thickness);
    let bend = min(f.thickness, 50.0) * layer.look.z * pow(max(1.0 - depth / max(reach, 0.01), 0.0), 2.4);
    let uv = (p - normal * bend * px) / layer.target_size;
    let level = layer.more.z;
    var sharp = mix(textureSampleLevel(half_blur, smooth_sampler, uv, 0.0), textureSampleLevel(quarter_blur, smooth_sampler, uv, 0.0), min(level, 1.0));
    sharp = mix(sharp, textureSampleLevel(soft_blur, smooth_sampler, uv, 0.0), max(level - 1.0, 0.0));
    // The wide blur bends less, so the rim picks up colour from outside.
    let near = (p - normal * bend * 0.35 * px) / layer.target_size;
    let wide = textureSampleLevel(wide_blur, smooth_sampler, near, 0.0);
    let behind = mix(wide.rgb, sharp.rgb, layer.look.y);

    var color = clamp(toned(behind), vec3f(0.0), vec3f(1.0));
    color = tinted(color, behind, f.tint);
    // Light falls from above and bounces off the lower rim.
    // A lens is lit all around.
    let lens = layer.more.y > 2.5;
    let facing = select(normal.y * normal.y, 1.0, lens);
    let clear = select(select(0.55, 1.0, layer.more.y > 1.5), 1.6, lens);
    let rim = 0.13 * clear * exp(-depth / 2.0) + 0.16 * clear * exp(-depth * 1.8);
    color += facing * rim;
    color = mix(color, vec3f(1.0), f.glow * 0.35);
    color = clamp(color, vec3f(0.0), vec3f(1.0));

    let alpha = cover + shade * (1.0 - cover);
    return vec4f(color * cover, alpha) * layer.more.x;
}

// Blurs what is under a bar and washes it out. `look` holds the page's
// background, which tells light from dark.
@fragment
fn scroll_edge(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = textureSampleLevel(wide_blur, smooth_sampler, at.xy / layer.target_size, 0.0).rgb;
    let page = layer.look.rgb;
    let light = min(0.518 + 0.55 * c, vec3f(1.0));
    let shown = select(mix(page, c, 0.46), light, luminance(page) > 0.5);
    return vec4f(shown, 1.0) * layer.more.x;
}
