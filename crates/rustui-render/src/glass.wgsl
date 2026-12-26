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
    // Reach of the corners at the top left, top right, bottom right, bottom left.
    reaches: vec4f,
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
    // Opacity, tone, which sharp texture to use, added light.
    more: vec4f,
    // Centre and half size of the selection mark.
    mark: vec4f,
    mark_opacity: f32,
    // 1 for sheets.
    sheet: f32,
    shapes: array<Shape, 8>,
}

@group(0) @binding(0) var<uniform> layer: Layer;
@group(1) @binding(0) var smooth_sampler: sampler;
@group(1) @binding(1) var full_picture: texture_2d<f32>;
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
    let r = select(select(s.reaches.w, s.reaches.x, p.y < 0.0), select(s.reaches.z, s.reaches.y, p.y < 0.0), p.x >= 0.0);
    let q = abs(p) - s.half_size + r;
    let outside = max(q, vec2f(0.0));
    let n = s.corner.y;
    // Exponents above 2 give iOS's continuous corners.
    let reach = pow(pow(outside.x, n) + pow(outside.y, n), 1.0 / n);
    // A capsule's straight edges start to curve a little before its ends.
    let bend = (abs(p.x) - s.half_size.x + r) / (0.35 * r);
    let eased = select(0.0, 0.011 * r * exp(-bend * bend), n < 2.01 && s.half_size.x > 1.4 * s.half_size.y);
    return reach + min(max(q.x, q.y), 0.0) - r + eased;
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

fn toned(c: vec3f, thickness: f32) -> vec3f {
    let y = luminance(c);
    let chroma = c - y;
    let tone = layer.more.y;
    // Large panes are more opaque, but not sheets.
    if tone < 0.5 {
        let large = clamp((thickness - 31.0) / 44.0, 0.0, 1.0) * (1.0 - layer.sheet);
        return 0.5235 + 0.505 * y - 0.035 * y * y + (0.01 + 0.07 * y * (1.0 - y)) * large + 0.931 * chroma;
    }
    if tone < 1.5 {
        let less = mix(0.3 * clamp((thickness - 36.0) / 16.0, 0.0, 1.0), 0.19, layer.sheet);
        return (0.1255 + y - 0.4 * y * y + (1.3 - 0.4 * y) * chroma) * (1.0 - less * y);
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

    // Beneath the glass: a soft shadow and a thin line where it meets the page,
    // which is at its darkest right at the edge.
    let below = merged_distance(p - vec2f(0.0, 5.0 * px));
    let spread = clamp(f.thickness * 0.3, 8.0, 28.0);
    let fall = clamp(1.0 - below / spread, 0.0, 1.0);
    var shade = layer.look.w * fall * fall * (3.0 - 2.0 * fall) * 0.5;
    let hairline = clamp(min(d_px + 0.5, 1.0 - 0.53 * (d_px - 0.5)), 0.0, 1.0);
    let side = normal.x * normal.x;
    // It takes away the same amount of light from any page.
    let page = luminance(textureSampleLevel(full_picture, smooth_sampler, at.xy / layer.target_size, 0.0).rgb);
    let line = select(vec2f(0.105, 0.31), vec2f(0.0, 0.31), dark) / max(page, 0.1);
    shade = max(shade, hairline * min(mix(line.x, line.y, side * sqrt(side)), 0.6) * min(layer.look.w * 100.0, 1.0));
    if cover <= 0.0 {
        // Around stained glass the line has its colour.
        let stain = 0.95 * hairline * f.tint.a;
        let alpha = mix(shade, 1.0, stain);
        return vec4f(0.87 * f.tint.rgb / max(f.tint.a, 0.001) * stain, alpha) * layer.more.x;
    }

    // The rim pulls the picture in from towards the middle.
    let depth = max(-d_px / px, 0.0);
    let reach = min(19.0, 0.65 * f.thickness);
    let bend = min(f.thickness, 50.0) * layer.look.z * pow(max(1.0 - depth / max(reach, 0.01), 0.0), 2.4);
    let uv = (p - normal * bend * px) / layer.target_size;
    let level = layer.more.z;
    var sharp = mix(textureSampleLevel(full_picture, smooth_sampler, uv, 0.0), textureSampleLevel(quarter_blur, smooth_sampler, uv, 0.0), min(level, 1.0));
    sharp = mix(sharp, textureSampleLevel(soft_blur, smooth_sampler, uv, 0.0), max(level - 1.0, 0.0));
    // The wide blur bends less, so the rim picks up colour from outside.
    let near = (p - normal * bend * 0.35 * px) / layer.target_size;
    let wide = textureSampleLevel(wide_blur, smooth_sampler, near, 0.0);
    // Where nothing is behind, as in a picture of its own, light glass is light.
    let bare = select(0.0, 1.0, layer.more.y < 0.5);
    let far = wide.rgb + bare * (1.0 - wide.a);
    let detail = (sharp.rgb + bare * (1.0 - sharp.a) - far) * layer.look.y;
    var behind = far + detail;
    // Light glass keeps only what is lighter than its surroundings, and dark
    // glass only what is darker.
    if layer.more.y < 0.5 {
        behind = far + max(detail, vec3f(0.0)) * 1.69;
    } else if dark {
        behind = far + min(detail, vec3f(0.0)) * 1.56;
    }

    var color = clamp(toned(behind, f.thickness), vec3f(0.0), vec3f(1.0));
    color = tinted(color, behind, f.tint);
    if layer.mark_opacity > 0.0 {
        let s = layer.shapes[0];
        let q = s.inverse.xy * p.x + s.inverse.zw * p.y + s.offset - layer.mark.xy;
        let round = min(layer.mark.z, layer.mark.w);
        let past = length(max(abs(q) - layer.mark.zw + round, vec2f(0.0))) - round;
        let marked = select(1.133 * color - 0.203, 0.84 * color - 0.063, dark);
        color = mix(color, max(marked, vec3f(0.0)), clamp(0.5 - past * px, 0.0, 1.0) * layer.mark_opacity);
    }
    // Light falls from above and bounces off the lower rim.
    let facing = normal.y * normal.y;
    let clear = select(0.55, 1.0, layer.more.y > 1.5);
    let rim = 0.13 * clear * exp(-depth / 2.0) + 0.16 * clear * exp(-depth * 1.8);
    color += facing * rim;
    color = mix(color + layer.more.w, vec3f(1.0), f.glow * 0.35);
    color = clamp(color, vec3f(0.0), vec3f(1.0));

    let alpha = cover + shade * (1.0 - cover);
    return vec4f(color * cover, alpha) * layer.more.x;
}

// Blurs what is under a bar and washes it out. `look` holds the page's
// background, which tells light from dark, and `more` whether the edge is soft
// and whether the bar is at the bottom. Two blurs add up: a faint one that
// grows from almost nothing at the bar's inner edge, and a wide one.
@fragment
fn scroll_edge(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let page = layer.look.rgb;
    let uv = at.xy / layer.target_size;
    let soft = layer.more.y > 0.5;
    let flipped = layer.more.z > 0.5;
    let inner = select(layer.bounds.w, layer.bounds.y, flipped);
    // Points from the inner edge.
    let depth = abs(inner - at.y) / layer.scale;
    let sigma = 1.1 + 2.7 * smoothstep(8.0, 44.0, depth);
    let softness = clamp((sigma * sigma - 1.0) / 11.5, 0.0, 1.0);
    let near = mix(textureSampleLevel(quarter_blur, smooth_sampler, uv, 0.0), textureSampleLevel(soft_blur, smooth_sampler, uv, 0.0), softness).rgb;
    // Widens the widest copy from 12 points to 29. The bar is mirrored at its
    // edges, so that what is beside it does not show.
    let low = layer.bounds.y;
    let high = layer.bounds.w;
    let margin = 10.0 * layer.scale;
    var wide = vec3f(0.0);
    var total = 0.0;
    for (var i = -2; i <= 2; i++) {
        var y = at.y + f32(i) * 26.0 * layer.scale;
        y = low + abs(y - low);
        y = high - abs(high - y);
        y = clamp(y, select(low, min(low + margin, high), flipped), select(max(high - margin, low), high, flipped));
        for (var j = -2; j <= 2; j++) {
            let x = at.x + f32(j) * 26.0 * layer.scale;
            let w = exp(-0.5 * f32(i * i + j * j));
            wide += w * textureSampleLevel(wide_blur, smooth_sampler, vec2f(x, y) / layer.target_size, 0.0).rgb;
            total += w;
        }
    }
    wide = mix(vec3f(luminance(wide)), wide, 1.5) / total;
    let detail = 0.18 * mix(vec3f(luminance(near)), near, 1.2);
    let light = 0.056 + 0.5 * page + detail + 0.287 * wide;
    let dark = 0.03 + 0.5 * page + detail + 0.204 * wide;
    let bright = luminance(page) > 0.5;
    var shown = clamp(select(dark, light, bright), vec3f(0.0), vec3f(1.0));
    if soft {
        let sharp = textureSampleLevel(full_picture, smooth_sampler, uv, 0.0).rgb;
        let below = mix(sharp, near, smoothstep(0.0, 18.0, depth));
        shown = mix(below, shown, min(depth / select(80.0, 108.0, flipped), 0.95));
    } else if abs(inner - at.y) < 1.0 {
        // A line one pixel thick closes the bar.
        shown = mix(shown, select(vec3f(1.0), vec3f(0.0), bright), 0.1);
    }
    return vec4f(shown, 1.0) * layer.more.x;
}

// A blur of what is behind, in the colours of a material: `look` and `more.x`
// are the brightness that five greys get, and `more.y` how much colour is left.
@fragment
fn material(@builtin(position) at: vec4f) -> @location(0) vec4f {
    // Widens the widest copy from 12 points to 23.
    let step = 17.0 * layer.scale;
    let low = max(layer.bounds.xy - 34.0 * layer.scale, vec2f(0.0));
    let high = min(layer.bounds.zw + 34.0 * layer.scale, layer.target_size) - 1.0;
    var sum = vec3f(0.0);
    var total = 0.0;
    for (var i = -2; i <= 2; i++) {
        for (var j = -2; j <= 2; j++) {
            let p = clamp(at.xy + vec2f(f32(j), f32(i)) * step, low, high);
            let w = exp(-0.32 * f32(i * i + j * j));
            sum += w * textureSampleLevel(wide_blur, smooth_sampler, p / layer.target_size, 0.0).rgb;
            total += w;
        }
    }
    let c = sum / total;
    let y = luminance(c);
    var greys = array<f32, 5>(layer.look.x, layer.look.y, layer.look.z, layer.look.w, layer.more.x);
    let k = clamp(y * 4.0, 0.0, 3.999);
    let grey = mix(greys[i32(k)], greys[i32(k) + 1], fract(k));
    return vec4f(clamp(grey + layer.more.y * (c - y), vec3f(0.0), vec3f(1.0)), 1.0);
}
