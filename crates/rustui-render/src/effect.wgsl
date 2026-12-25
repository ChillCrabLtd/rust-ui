// Changes a picture that was drawn on its own. Everything is in pixels.

struct Change {
    // Quad to draw.
    bounds: vec4f,
    target_size: vec2f,
    unused: vec2f,
    // Rows of a matrix: for colours with a constant at the end, or for places.
    rows: array<vec4f, 3>,
}

@group(0) @binding(0) var<uniform> change: Change;
@group(1) @binding(0) var smooth_sampler: sampler;
@group(1) @binding(1) var picture: texture_2d<f32>;

@vertex
fn pane(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    let p = mix(change.bounds.xy, change.bounds.zw, corner) / change.target_size;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

@fragment
fn recolor(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = textureSampleLevel(picture, smooth_sampler, at.xy / change.target_size, 0.0);
    if c.a <= 0.0 {
        return vec4f(0.0);
    }
    let plain = vec4f(c.rgb / c.a, 1.0);
    let changed = vec3f(dot(change.rows[0], plain), dot(change.rows[1], plain), dot(change.rows[2], plain));
    return vec4f(clamp(changed, vec3f(0.0), vec3f(1.0)) * c.a, c.a);
}

// Finds what is seen here with the inverse of a projection.
@fragment
fn project(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec3f(at.xy, 1.0);
    let q = vec3f(dot(change.rows[0].xyz, p), dot(change.rows[1].xyz, p), dot(change.rows[2].xyz, p));
    // Behind the eye.
    if q.z <= 1e-6 {
        return vec4f(0.0);
    }
    return textureSampleLevel(picture, smooth_sampler, q.xy / q.z / change.target_size, 0.0);
}
