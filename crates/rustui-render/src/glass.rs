//! The passes that draw Liquid Glass over a picture.

use crate::gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use rustui_core::geometry::{Affine, Rect};
use rustui_core::scene::{Frost, GlassLayer, GlassTone, Lens};
use wgpu::TextureUsages as Usage;

/// Colour format of the blurred copies.
const COPY: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Space between the uniforms of two layers; every device accepts 256.
const SLOT: u64 = (size_of::<LayerUniform>() as u64).next_multiple_of(256);
/// Blurred copies reach this many points past the glass that reads them.
const MARGIN: f64 = 40.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShapeUniform {
    inverse: [f32; 4],
    offset: [f32; 2],
    half_size: [f32; 2],
    corner: [f32; 4],
    glow_at: [f32; 2],
    unused: [f32; 2],
    tint: [f32; 4],
    reaches: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LayerUniform {
    bounds: [f32; 4],
    target_size: [f32; 2],
    scale: f32,
    count: f32,
    look: [f32; 4],
    more: [f32; 4],
    /// Centre and half size of the selection mark.
    mark: [f32; 4],
    mark_opacity: f32,
    sheet: f32,
    unused: [f32; 2],
    shapes: [ShapeUniform; GlassLayer::MAX_SHAPES],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LensUniform {
    bounds: [f32; 4],
    target_size: [f32; 2],
    opacity: f32,
    strength: f32,
    inverse: [f32; 4],
    offset: [f32; 2],
    half_size: [f32; 2],
    prism: f32,
    unused: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ChangeUniform {
    bounds: [f32; 4],
    target_size: [f32; 2],
    unused: [f32; 2],
    rows: [[f32; 4]; 3],
}
/// What to do with a picture that was drawn on its own.
pub enum Change {
    Keep,
    /// Takes away what the picture covers.
    Cut,
    /// Rows of a matrix for red, green, blue and one.
    Color([[f32; 4]; 3]),
    /// The place in the picture, in pixels, that is seen at another place.
    Project([[f32; 4]; 3]),
}

/// What a glass pass draws. Areas are in points.
pub enum Pane<'a> {
    Glass(&'a GlassLayer),
    Edge { rect: Rect, color: [f32; 4], soft: bool, bottom: bool },
}
pub struct Placed<'a> {
    pub pane: Pane<'a>,
    pub clip: Rect,
    pub opacity: f32,
}
impl Placed<'_> {
    pub fn bounds(&self) -> Rect {
        let r = match &self.pane {
            Pane::Glass(l) => l.bounds(),
            Pane::Edge { rect, .. } => *rect,
        };
        r.intersect(self.clip)
    }
    /// Whether this needs the blur that large panes and bars show.
    fn soft(&self) -> bool {
        match &self.pane {
            Pane::Glass(l) => sharpness(l) > 1.0,
            Pane::Edge { .. } => true,
        }
    }
}

/// Which of the less blurred copies glass shows: 0 is the sharpest, 2 the
/// softest. Larger panes scatter more light.
fn sharpness(l: &GlassLayer) -> f32 {
    if l.tone == GlassTone::Clear {
        return 1.0;
    }
    let half = l.shapes.iter().map(|s| s.rect.width().min(s.rect.height()) / 2.0).fold(0.0, f64::max);
    ((half - 31.0) / 14.0).clamp(0.0, 2.0) as f32
}

struct Copies {
    size: (u32, u32),
    scale: f64,
    /// Destinations in the order they are drawn, each with the binding of its
    /// source. The first reads the picture itself.
    steps: Vec<Step>,
    uniforms: wgpu::BindGroup,
    results: wgpu::BindGroup,
    /// The picture as lenses see it, and what they read; made when first needed.
    lens: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}
struct Step {
    pass: Pass,
    /// Target pixels to one pixel of the destination.
    shrink: u32,
    to: wgpu::TextureView,
    /// `None` reads the picture.
    from: Option<wgpu::BindGroup>,
    /// Only needed for large panes and under bars.
    soft: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Copy,
    Halve,
    Gauss,
}

pub struct Glass {
    gpu: Gpu,
    sampler: wgpu::Sampler,
    uniform_layout: wgpu::BindGroupLayout,
    source_layout: wgpu::BindGroupLayout,
    result_layout: wgpu::BindGroupLayout,
    keep: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    gauss: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    edge: wgpu::RenderPipeline,
    lens: wgpu::RenderPipeline,
    material: wgpu::RenderPipeline,
    recolor: wgpu::RenderPipeline,
    project: wgpu::RenderPipeline,
    cut: wgpu::RenderPipeline,
    /// What is seen through holes in the picture.
    pub backdrop: [f32; 4],
    format: wgpu::TextureFormat,
    layers: wgpu::Buffer,
    layer_binding: wgpu::BindGroup,
    data: Vec<u8>,
    copies: Option<Copies>,
}

impl Glass {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = |label, source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) })
        };
        let (blur, glass) = (shader("blur", include_str!("blur.wgsl")), shader("glass", include_str!("glass.wgsl")));
        let (lens, effect) = (shader("lens", include_str!("lens.wgsl")), shader("effect", include_str!("effect.wgsl")));
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None },
                count: None,
            }],
        });
        let textures = |count: u32| {
            let sampler = wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            };
            let texture = |i| wgpu::BindGroupLayoutEntry {
                binding: i,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            let entries: Vec<_> = std::iter::once(sampler).chain((1..=count).map(texture)).collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("textures"), entries: &entries })
        };
        let (source_layout, result_layout) = (textures(1), textures(4));
        let pipeline = |module: &wgpu::ShaderModule, vertex, fragment, second: &wgpu::BindGroupLayout, format, blend, strip| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(fragment),
                bind_group_layouts: &[Some(&uniform_layout), Some(second)],
                immediate_size: 0,
            });
            let topology = if strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module, entry_point: Some(vertex), buffers: &[], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fragment),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let cut =
            wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (layers, layer_binding) = layer_buffer(gpu, &uniform_layout, 16);
        Glass {
            keep: pipeline(&blur, "screen", "copy", &source_layout, COPY, over, false),
            halve: pipeline(&blur, "screen", "halve", &source_layout, COPY, over, false),
            gauss: pipeline(&blur, "screen", "gauss", &source_layout, COPY, None, false),
            copy: pipeline(&blur, "screen", "copy", &source_layout, format, None, false),
            glass: pipeline(&glass, "pane", "glass", &result_layout, format, over, true),
            edge: pipeline(&glass, "pane", "scroll_edge", &result_layout, format, over, true),
            lens: pipeline(&lens, "pane", "magnify", &source_layout, format, over, true),
            material: pipeline(&glass, "pane", "material", &result_layout, format, None, true),
            recolor: pipeline(&effect, "pane", "recolor", &source_layout, format, None, true),
            project: pipeline(&effect, "pane", "project", &source_layout, format, None, true),
            cut: pipeline(&effect, "pane", "project", &source_layout, format, Some(wgpu::BlendState { color: cut, alpha: cut }), true),
            backdrop: [0.0; 4],
            format,
            gpu: gpu.clone(),
            sampler,
            uniform_layout,
            source_layout,
            result_layout,
            layers,
            layer_binding,
            data: Vec::new(),
            copies: None,
        }
    }

    /// Prepares for a frame with up to `count` layers.
    pub fn begin(&mut self, count: usize, size: (u32, u32), scale: f64) {
        self.data.clear();
        if count == 0 {
            return;
        }
        if self.layers.size() < count as u64 * SLOT {
            (self.layers, self.layer_binding) = layer_buffer(&self.gpu, &self.uniform_layout, count.next_power_of_two() as u64);
        }
        if self.copies.as_ref().is_none_or(|c| c.size != size || c.scale != scale) {
            self.copies = Some(self.make_copies(size, scale));
        }
    }

    /// Uploads what the frame's passes read. Call it before submitting them.
    pub fn finish(&mut self) {
        if !self.data.is_empty() {
            self.gpu.queue.write_buffer(&self.layers, 0, &self.data);
        }
    }

    /// Draws `panes`, none of which overlap, over the picture in `target`.
    pub fn draw(&mut self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, panes: &[Placed]) {
        let Some(copies) = &self.copies else { return };
        let (width, height) = copies.size;
        let scale = copies.scale;
        let window = Rect::new(0.0, 0.0, width.into(), height.into());
        let visible: Vec<(&Placed, Rect)> =
            panes.iter().map(|p| (p, p.bounds().scale_from_origin(scale).intersect(window))).filter(|(p, r)| r.area() > 0.0 && p.opacity > 0.0).collect();
        if visible.is_empty() {
            return;
        }
        let areas: Vec<Rect> = visible.iter().map(|(_, r)| *r).collect();
        self.blur(encoder, copies, target, &areas, visible.iter().any(|(p, _)| p.soft()));
        let mut pass = begin(encoder, target, wgpu::LoadOp::Load);
        pass.set_bind_group(1, &copies.results, &[]);
        for (p, r) in visible {
            let offset = self.data.len() as u32;
            self.data.extend_from_slice(bytemuck::bytes_of(&uniform(p, r, copies.size, scale)));
            self.data.resize(self.data.len().next_multiple_of(SLOT as usize), 0);
            pass.set_pipeline(if matches!(p.pane, Pane::Glass(_)) { &self.glass } else { &self.edge });
            pass.set_bind_group(0, &self.layer_binding, &[offset]);
            if scissor(&mut pass, r, width, height) {
                pass.draw(0..4, 0..1);
            }
        }
    }

    fn push_uniform(&mut self, uniform: &impl Pod) -> u32 {
        let offset = self.data.len() as u32;
        self.data.extend_from_slice(bytemuck::bytes_of(uniform));
        self.data.resize(self.data.len().next_multiple_of(SLOT as usize), 0);
        offset
    }

    /// Fills an area of `to`, in pixels, with a material over the picture.
    pub fn material(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, frost: Frost, area: Rect, to: &wgpu::TextureView) {
        let Some(copies) = &self.copies else { return };
        let (size, scale) = (copies.size, copies.scale);
        self.blur(encoder, copies, picture, &[area], false);
        let [a, b, c, d, e] = frost.greys;
        let bounds = [area.x0 as f32, area.y0 as f32, area.x1 as f32, area.y1 as f32];
        let u = LayerUniform {
            bounds,
            target_size: [size.0 as f32, size.1 as f32],
            scale: scale as f32,
            look: [a, b, c, d],
            more: [e, frost.chroma, 0.0, 0.0],
            ..Zeroable::zeroed()
        };
        let offset = self.push_uniform(&u);
        let Some(copies) = &self.copies else { return };
        let mut pass = begin(encoder, to, wgpu::LoadOp::Load);
        pass.set_pipeline(&self.material);
        pass.set_bind_group(0, &self.layer_binding, &[offset]);
        pass.set_bind_group(1, &copies.results, &[]);
        if scissor(&mut pass, area, size.0, size.1) {
            pass.draw(0..4, 0..1);
        }
    }

    /// Draws a changed copy of a picture into an area of `to`, in pixels.
    pub fn change(&mut self, encoder: &mut wgpu::CommandEncoder, from: &wgpu::TextureView, change: &Change, area: Rect, to: &wgpu::TextureView) {
        let size = (to.texture().width(), to.texture().height());
        let rows = match change {
            Change::Keep | Change::Cut => std::array::from_fn(|i| std::array::from_fn(|j| f32::from(u8::from(i == j)))),
            Change::Color(rows) | Change::Project(rows) => *rows,
        };
        let bounds = [area.x0 as f32, area.y0 as f32, area.x1 as f32, area.y1 as f32];
        let offset = self.push_uniform(&ChangeUniform { bounds, target_size: [size.0 as f32, size.1 as f32], unused: [0.0; 2], rows });
        let source = self.source(from);
        let mut pass = begin(encoder, to, wgpu::LoadOp::Load);
        pass.set_pipeline(match change {
            Change::Color(_) => &self.recolor,
            Change::Cut => &self.cut,
            Change::Keep | Change::Project(_) => &self.project,
        });
        pass.set_bind_group(0, &self.layer_binding, &[offset]);
        pass.set_bind_group(1, &source, &[]);
        if scissor(&mut pass, area, size.0, size.1) {
            pass.draw(0..4, 0..1);
        }
    }
    pub fn clear(&self, encoder: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        drop(begin(encoder, to, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)));
    }

    /// Draws a lens over the picture in `target`. `inside` draws what is seen
    /// only through the lens.
    pub fn draw_lens(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (lens, clip, opacity): (&Lens, Rect, f32),
        inside: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) {
        let Some(copies) = &self.copies else { return };
        let (size, scale) = (copies.size, copies.scale);
        let window = Rect::new(0.0, 0.0, size.0.into(), size.1.into());
        let area = lens.bounds().intersect(clip).scale_from_origin(scale).intersect(window);
        if area.area() <= 0.0 || opacity <= 0.0 || lens.strength <= 0.0 {
            return;
        }
        if copies.lens.is_none() {
            let texture = self.gpu.texture("through the lens", size, self.format, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING);
            let view = texture.create_view(&Default::default());
            let binding = self.source(&view);
            if let Some(copies) = &mut self.copies {
                copies.lens = Some((view, binding));
            }
        }
        let Some(copies) = &self.copies else { return };
        let Some((view, binding)) = &copies.lens else { return };
        {
            let mut pass = begin(encoder, view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            pass.set_pipeline(&self.copy);
            pass.set_bind_group(0, &self.layer_binding, &[0]);
            pass.set_bind_group(1, &self.source(target), &[]);
            if scissor(&mut pass, area.inflate(MARGIN * scale, MARGIN * scale).intersect(window), size.0, size.1) {
                pass.draw(0..3, 0..1);
            }
        }
        inside(encoder, view);
        let c = (Affine::scale(scale) * lens.transform * Affine::translate(lens.rect.center().to_vec2())).inverse().as_coeffs().map(|v| v as f32);
        let uniform = LensUniform {
            bounds: [area.x0 as f32, area.y0 as f32, area.x1 as f32, area.y1 as f32],
            target_size: [size.0 as f32, size.1 as f32],
            opacity,
            strength: lens.strength,
            inverse: [c[0], c[1], c[2], c[3]],
            offset: [c[4], c[5]],
            half_size: [lens.rect.width() as f32 / 2.0, lens.rect.height() as f32 / 2.0],
            prism: f32::from(u8::from(lens.prism)),
            unused: [0.0; 3],
        };
        let offset = self.data.len() as u32;
        self.data.extend_from_slice(bytemuck::bytes_of(&uniform));
        self.data.resize(self.data.len().next_multiple_of(SLOT as usize), 0);
        let mut pass = begin(encoder, target, wgpu::LoadOp::Load);
        pass.set_pipeline(&self.lens);
        pass.set_bind_group(0, &self.layer_binding, &[offset]);
        pass.set_bind_group(1, binding, &[]);
        if scissor(&mut pass, area, size.0, size.1) {
            pass.draw(0..4, 0..1);
        }
    }

    /// Makes the blurred copies of `areas` of a picture, given in pixels.
    fn blur(&self, encoder: &mut wgpu::CommandEncoder, copies: &Copies, target: &wgpu::TextureView, areas: &[Rect], soft: bool) {
        let window = Rect::new(0.0, 0.0, copies.size.0.into(), copies.size.1.into());
        let scale = copies.scale;
        let picture = self.source(target);
        for (i, step) in copies.steps.iter().enumerate().filter(|(_, s)| soft || !s.soft) {
            let [r, g, b, a] = self.backdrop.map(f64::from);
            let below = if step.from.is_none() { wgpu::Color { r, g, b, a } } else { wgpu::Color::TRANSPARENT };
            let mut pass = begin(encoder, &step.to, wgpu::LoadOp::Clear(below));
            pass.set_pipeline(match step.pass {
                Pass::Copy => &self.keep,
                Pass::Halve => &self.halve,
                Pass::Gauss => &self.gauss,
            });
            pass.set_bind_group(0, &copies.uniforms, &[i as u32 * 256]);
            pass.set_bind_group(1, step.from.as_ref().unwrap_or(&picture), &[]);
            for r in areas {
                let texture = step.to.texture();
                let area = r.inflate(MARGIN * scale, MARGIN * scale).intersect(window).scale_from_origin(1.0 / f64::from(step.shrink));
                if scissor(&mut pass, area, texture.width(), texture.height()) {
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }

    /// Copies a finished picture to a target of the same size.
    pub fn present(&self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, target: &wgpu::TextureView) {
        let mut pass = begin(encoder, target, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &self.layer_binding, &[0]);
        pass.set_bind_group(1, &self.source(picture), &[]);
        pass.draw(0..3, 0..1);
    }

    fn source(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source"),
            layout: &self.source_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
            ],
        })
    }

    fn make_copies(&self, size: (u32, u32), scale: f64) -> Copies {
        let view = |label, shrink: u32| {
            let size = (size.0.div_ceil(shrink), size.1.div_ceil(shrink));
            self.gpu.texture(label, size, COPY, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING).create_view(&Default::default())
        };
        let (full, half, quarter, eighth) = (view("full", 1), view("half", 2), view("quarter", 4), view("eighth", 8));
        let (soft, soft_across, wide_across) = (view("soft", 4), view("soft across", 4), view("wide across", 8));
        // Standard deviations, in points, of the two wide blurs.
        let (soft_sigma, wide_sigma) = (3.4 * scale / 4.0, 12.0 * scale / 8.0);
        let mut steps = Vec::new();
        let mut uniforms: Vec<[f32; 64]> = Vec::new();
        let mut step = |pass, shrink, from: Option<&wgpu::TextureView>, to: &wgpu::TextureView, across: (f32, f32), sigma: f64, soft| {
            let (w, h) = from.map_or(size, |v| (v.texture().width(), v.texture().height()));
            let mut u = [0.0; 64];
            (u[0], u[1], u[2]) = (across.0 / w as f32, across.1 / h as f32, sigma as f32);
            uniforms.push(u);
            steps.push(Step { pass, shrink, to: to.clone(), from: from.map(|v| self.source(v)), soft });
        };
        step(Pass::Copy, 1, None, &full, (1.0, 1.0), 1.0, false);
        step(Pass::Halve, 2, None, &half, (1.0, 1.0), 1.0, false);
        step(Pass::Halve, 4, Some(&half), &quarter, (1.0, 1.0), 1.0, false);
        step(Pass::Gauss, 4, Some(&quarter), &soft_across, (1.0, 0.0), soft_sigma, true);
        step(Pass::Gauss, 4, Some(&soft_across), &soft, (0.0, 1.0), soft_sigma, true);
        step(Pass::Halve, 8, Some(&quarter), &eighth, (1.0, 1.0), 1.0, false);
        step(Pass::Gauss, 8, Some(&eighth), &wide_across, (1.0, 0.0), wide_sigma, false);
        step(Pass::Gauss, 8, Some(&wide_across), &eighth, (0.0, 1.0), wide_sigma, false);
        let device = &self.gpu.device;
        let bytes: &[u8] = bytemuck::cast_slice(&uniforms);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blur"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.gpu.queue.write_buffer(&buffer, 0, bytes);
        Copies {
            size,
            scale,
            steps,
            uniforms: uniform_binding(&self.gpu, &self.uniform_layout, &buffer, 16),
            results: results(&self.gpu, &self.result_layout, &self.sampler, [&full, &quarter, &soft, &eighth]),
            lens: None,
        }
    }
}

/// Binds the textures that glass reads, from sharp to blurred.
fn results(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, views: [&wgpu::TextureView; 4]) -> wgpu::BindGroup {
    let sampler = wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(sampler) };
    let textures = views.into_iter().zip(1..).map(|(v, binding)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) });
    let entries: Vec<_> = std::iter::once(sampler).chain(textures).collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("blurred"), layout, entries: &entries })
}

fn layer_buffer(gpu: &Gpu, layout: &wgpu::BindGroupLayout, count: u64) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glass"),
        size: count * SLOT,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let binding = uniform_binding(gpu, layout, &buffer, size_of::<LayerUniform>() as u64);
    (buffer, binding)
}

fn uniform_binding(gpu: &Gpu, layout: &wgpu::BindGroupLayout, buffer: &wgpu::Buffer, size: u64) -> wgpu::BindGroup {
    let binding = wgpu::BufferBinding { buffer, offset: 0, size: wgpu::BufferSize::new(size) };
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("uniforms"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(binding) }],
    })
}

fn begin<'a>(encoder: &'a mut wgpu::CommandEncoder, to: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("glass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        occlusion_query_set: None,
        timestamp_writes: None,
        multiview_mask: None,
    })
}

/// Limits drawing to an area; returns false if nothing is left.
fn scissor(pass: &mut wgpu::RenderPass, r: Rect, width: u32, height: u32) -> bool {
    let (x0, y0) = (r.x0.floor().max(0.0) as u32, r.y0.floor().max(0.0) as u32);
    let (x1, y1) = ((r.x1.ceil() as u32).min(width), (r.y1.ceil() as u32).min(height));
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
    true
}

fn uniform(p: &Placed, area: Rect, size: (u32, u32), scale: f64) -> LayerUniform {
    let f = |r: Rect| [r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32];
    let mut u = LayerUniform { bounds: f(area), target_size: [size.0 as f32, size.1 as f32], scale: scale as f32, ..Zeroable::zeroed() };
    match &p.pane {
        Pane::Edge { rect, color, soft, bottom } => {
            u.bounds = f(rect.scale_from_origin(scale));
            u.look = *color;
            u.more = [p.opacity, f32::from(u8::from(*soft)), f32::from(u8::from(*bottom)), 0.0];
        }
        Pane::Glass(l) => {
            let shapes = &l.shapes[..l.shapes.len().min(GlassLayer::MAX_SHAPES)];
            u.count = shapes.len() as f32;
            u.look = [l.blend as f32, l.clarity, l.refraction, l.shadow];
            u.more = [p.opacity * l.opacity, l.tone as u8 as f32, sharpness(l), l.light];
            u.sheet = f32::from(u8::from(l.sheet));
            if let (Some((r, opacity)), Some(s)) = (l.mark, shapes.first()) {
                let c = r.center() - s.rect.center();
                u.mark = [c.x as f32, c.y as f32, r.width() as f32 / 2.0, r.height() as f32 / 2.0];
                u.mark_opacity = opacity;
            }
            for (to, s) in u.shapes.iter_mut().zip(shapes) {
                let half = (s.rect.width() / 2.0, s.rect.height() / 2.0);
                let shortest = half.0.min(half.1).max(0.01);
                let radius = s.radius.clamp(0.01, shortest);
                // The power curve that is closest to Apple's continuous corners,
                // whose curve starts later on short sides.
                let stretch = |radius: f64| {
                    let room = shortest / radius;
                    if room < 1.19 { room } else { (1.19 + (room - 1.19) * 0.17).min(1.26) }
                };
                let exponent = 2.0 + 2.5 * (stretch(radius) - 1.0);
                let reaches = s.corners.unwrap_or([radius; 4]).map(|r| {
                    let r = r.clamp(0.01, shortest);
                    (r * stretch(r)) as f32
                });
                let local = (Affine::scale(scale) * s.transform * Affine::translate(s.rect.center().to_vec2())).inverse().as_coeffs();
                let c = local.map(|v| v as f32);
                *to = ShapeUniform {
                    inverse: [c[0], c[1], c[2], c[3]],
                    offset: [c[4], c[5]],
                    half_size: [half.0 as f32, half.1 as f32],
                    corner: [(radius * stretch(radius)) as f32, exponent as f32, s.glow, 0.0],
                    glow_at: [(s.glow_at.x - s.rect.center().x) as f32, (s.glow_at.y - s.rect.center().y) as f32],
                    unused: [0.0; 2],
                    tint: s.tint,
                    reaches,
                };
            }
        }
    }
    u
}
