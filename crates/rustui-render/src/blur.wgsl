// Full-screen passes, limited by a scissor to the areas glass needs.

struct Blur {
    // One texel of the source along the blur's direction.
    step: vec2f,
    // Standard deviation in source texels.
    sigma: f32,
    unused: f32,
}

@group(0) @binding(0) var<uniform> blur: Blur;
@group(1) @binding(0) var smooth_sampler: sampler;
@group(1) @binding(1) var source: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn screen(@builtin(vertex_index) i: u32) -> Corner {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Corner(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

@fragment
fn copy(in: Corner) -> @location(0) vec4f {
    return textureSampleLevel(source, smooth_sampler, in.uv, 0.0);
}

// Halves the size, averaging 16 texels with 4 samples.
@fragment
fn halve(in: Corner) -> @location(0) vec4f {
    let s = blur.step;
    return 0.25 * (
        textureSampleLevel(source, smooth_sampler, in.uv + vec2f(-s.x, -s.y), 0.0) +
        textureSampleLevel(source, smooth_sampler, in.uv + vec2f(s.x, -s.y), 0.0) +
        textureSampleLevel(source, smooth_sampler, in.uv + vec2f(-s.x, s.y), 0.0) +
        textureSampleLevel(source, smooth_sampler, in.uv + vec2f(s.x, s.y), 0.0)
    );
}

@fragment
fn gauss(in: Corner) -> @location(0) vec4f {
    let k = -0.5 / (blur.sigma * blur.sigma);
    var sum = textureSampleLevel(source, smooth_sampler, in.uv, 0.0);
    var total = 1.0;
    let radius = i32(min(ceil(blur.sigma * 2.5), 16.0));
    // Each sample falls between two texels and reads both.
    for (var i = 1; i <= radius; i += 2) {
        let a = f32(i);
        let wa = exp(k * a * a);
        let wb = exp(k * (a + 1.0) * (a + 1.0));
        let w = wa + wb;
        let at = blur.step * (a + wb / w);
        sum += w * (textureSampleLevel(source, smooth_sampler, in.uv + at, 0.0) + textureSampleLevel(source, smooth_sampler, in.uv - at, 0.0));
        total += 2.0 * w;
    }
    return sum / total;
}
