//! Draws a [`Scene`] on the GPU.
//!
//! Shapes and text go through vello_gpu. Glass needs a copy of what is behind
//! it, so a frame is drawn in turns: everything below a pane, then the pane,
//! then what is above it. Panes that do not overlap share a turn.

#[cfg(target_vendor = "apple")]
mod emoji;
mod glass;
mod gpu;

pub use gpu::Gpu;
pub use wgpu;

use glass::{Glass, Pane, Placed};
use rustui_core::accessibility::AccessibilitySettings;
use rustui_core::geometry::{Affine, Insets, Rect, Size};
use rustui_core::host::Host;
use rustui_core::resource::Locale;
use rustui_core::scene::{DrawOp, Lens, Scene};
use rustui_core::style::ColorScheme;
use rustui_core::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use vello_gpu::color::{AlphaColor, Srgb};
use vello_gpu::kurbo::{Cap, Join, Stroke};
use vello_gpu::peniko::{Brush, Extend, ImageAlphaType, ImageData, ImageQuality, ImageSampler};
use vello_gpu::{Image, ImageSource, Resources, TargetInit, TextureBindings, TextureId, TextureRegion};
use wgpu::TextureUsages as Usage;

/// Draws scenes to textures of one format.
pub struct Renderer {
    gpu: Gpu,
    format: wgpu::TextureFormat,
    vello: vello_gpu::Renderer,
    resources: Resources,
    /// What is below the glass being gathered, and what is above it.
    below: Canvas,
    above: Canvas,
    /// What is seen only through a lens.
    inside: Canvas,
    glass: Glass,
    #[cfg(target_vendor = "apple")]
    emoji: emoji::Emoji,
    /// Stands in for targets that shaders cannot read.
    picture: Option<wgpu::Texture>,
    images: HashMap<u64, CachedImage>,
    bindings: TextureBindings,
    frame: u64,
    size: (u32, u32),
}
struct CachedImage {
    opaque: bool,
    used: u64,
}

impl Renderer {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let config = vello_gpu::RenderTargetConfig { format, width: 1, height: 1 };
        let (vello, resources) = vello_gpu::Renderer::new(&gpu.device, &gpu.queue, &config);
        Renderer {
            glass: Glass::new(gpu, format),
            #[cfg(target_vendor = "apple")]
            emoji: Default::default(),
            gpu: gpu.clone(),
            format,
            vello,
            resources,
            below: Canvas::new(1, 1),
            above: Canvas::new(1, 1),
            inside: Canvas::new(1, 1),
            picture: None,
            images: HashMap::new(),
            bindings: TextureBindings::new(),
            frame: 0,
            size: (0, 0),
        }
    }

    /// Draws a scene over the whole of `target`, `scale` pixels to the point.
    pub fn render(&mut self, scene: &Scene, scale: f64, target: &wgpu::Texture) {
        let size = (target.width(), target.height());
        let (Ok(w), Ok(h)) = (u16::try_from(size.0), u16::try_from(size.1)) else { return };
        if self.size != size {
            self.size = size;
            (self.below, self.above, self.inside) = (Canvas::new(w, h), Canvas::new(w, h), Canvas::new(w, h));
            self.picture = None;
        }
        self.frame += 1;
        let ops = &scene.ops[..];
        #[cfg(target_vendor = "apple")]
        let ops = &self.emoji.drawn(ops, scale)[..];
        self.upload_images(ops);

        let target = target.create_view(&Default::default());
        let panes = ops.iter().filter(|op| matches!(op, DrawOp::Glass(_) | DrawOp::Lens { .. } | DrawOp::ScrollEdge { .. })).count();
        self.glass.begin(panes, size, scale);
        let direct = panes == 0 || target.texture().usage().contains(Usage::TEXTURE_BINDING);
        let picture = if direct {
            target.clone()
        } else {
            let (gpu, format) = (&self.gpu, self.format);
            let texture = self.picture.get_or_insert_with(|| gpu.texture("picture", size, format, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING));
            texture.create_view(&Default::default())
        };
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });

        let window = Rect::new(0.0, 0.0, size.0 as f64 / scale, size.1 as f64 / scale);
        let mut open: Vec<Open> = Vec::new();
        let mut waiting: Vec<Placed> = Vec::new();
        let mut first = true;
        self.below.begin(&open, scale);
        for op in ops {
            let clip = open.last().map_or(window, |o| o.clip);
            let pane = match op {
                DrawOp::Glass(layer) => Pane::Glass(layer),
                DrawOp::Lens { lens, content } => {
                    // Everything below has to be in the picture first.
                    if !waiting.is_empty() {
                        self.flush(&mut encoder, &picture, &mut first, &waiting);
                        waiting.clear();
                        std::mem::swap(&mut self.below, &mut self.above);
                    }
                    self.below.end(&open);
                    self.flush(&mut encoder, &picture, &mut first, &[]);
                    let opacity = open.last().map_or(1.0, |o| o.opacity);
                    self.draw_lens(&mut encoder, &picture, (lens, clip, opacity), content, scale);
                    self.below.begin(&open, scale);
                    continue;
                }
                DrawOp::ScrollEdge { rect, color, transform } => Pane::Edge { rect: transform.transform_rect_bbox(*rect), color: *color },
                DrawOp::PushClip { path, transform } => {
                    let area = transform.transform_rect_bbox(path.control_box());
                    open.push(Open { clip: clip.intersect(area), opacity: open.last().map_or(1.0, |o| o.opacity), op });
                    self.top(&waiting).push(op, scale);
                    continue;
                }
                DrawOp::PushOpacity(a) => {
                    open.push(Open { clip, opacity: open.last().map_or(1.0, |o| o.opacity) * a, op });
                    self.top(&waiting).push(op, scale);
                    continue;
                }
                DrawOp::Pop => {
                    if let Some(o) = open.pop() {
                        self.top(&waiting).pop(o.op);
                    }
                    continue;
                }
                _ => {
                    let images = &self.images;
                    let canvas = if waiting.is_empty() { &mut self.below } else { &mut self.above };
                    canvas.draw(op, scale, clip, &mut self.resources, images);
                    continue;
                }
            };
            let placed = Placed { pane, clip, opacity: open.last().map_or(1.0, |o| o.opacity) };
            let area = placed.bounds();
            let covers = |r: &Rect| r.intersect(area).area() > 0.0;
            if !waiting.is_empty() && (self.above.drawn.iter().any(covers) || waiting.iter().any(|p| covers(&p.bounds()))) {
                self.flush(&mut encoder, &picture, &mut first, &waiting);
                waiting.clear();
                std::mem::swap(&mut self.below, &mut self.above);
            }
            if waiting.is_empty() {
                self.below.end(&open);
                self.above.begin(&open, scale);
            }
            waiting.push(placed);
        }
        self.flush(&mut encoder, &picture, &mut first, &waiting);
        if !waiting.is_empty() {
            std::mem::swap(&mut self.below, &mut self.above);
            self.flush(&mut encoder, &picture, &mut first, &[]);
        }
        if !direct {
            self.glass.present(&mut encoder, &picture, &target);
        }
        self.glass.finish();
        self.gpu.queue.submit([encoder.finish()]);
        let (frame, bindings) = (self.frame, &mut self.bindings);
        self.images.retain(|id, i| {
            let keep = frame - i.used < 120;
            if !keep {
                bindings.remove(TextureId(*id));
            }
            keep
        });
    }

    fn top(&mut self, waiting: &[Placed]) -> &mut Canvas {
        if waiting.is_empty() { &mut self.below } else { &mut self.above }
    }

    /// Draws what is below, then the glass over it.
    fn flush(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, first: &mut bool, panes: &[Placed]) {
        if *first || !self.below.drawn.is_empty() {
            let mut options = vello_gpu::RenderOptions::default();
            if !std::mem::take(first) {
                options.target_init = TargetInit::SrcOver;
            }
            let target = vello_gpu::RenderTarget { view: picture, depth_view: None };
            // A scene too complex for the device is dropped rather than fatal.
            if let Err(e) = self.vello.render(&self.below.scene, &mut self.resources, encoder, target, &self.bindings, options) {
                eprintln!("rustui: part of a frame was not drawn: {e}");
            }
        }
        if !panes.is_empty() {
            self.glass.draw(encoder, picture, panes);
        }
    }

    fn draw_lens(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, placed: (&Lens, Rect, f32), content: &[DrawOp], scale: f64) {
        self.inside.begin(&[], scale);
        let clip = Rect::new(0.0, 0.0, f64::from(self.size.0) / scale, f64::from(self.size.1) / scale);
        let mut layers = Vec::new();
        for op in content {
            match op {
                DrawOp::PushClip { .. } | DrawOp::PushOpacity(_) => {
                    self.inside.push(op, scale);
                    layers.push(op);
                }
                DrawOp::Pop => layers.pop().into_iter().for_each(|o| self.inside.pop(o)),
                _ => self.inside.draw(op, scale, clip, &mut self.resources, &self.images),
            }
        }
        let (vello, resources, inside, bindings) = (&mut self.vello, &mut self.resources, &self.inside, &self.bindings);
        self.glass.draw_lens(encoder, picture, placed, |encoder, view| {
            if !inside.drawn.is_empty() {
                let mut options = vello_gpu::RenderOptions::default();
                options.target_init = TargetInit::SrcOver;
                let target = vello_gpu::RenderTarget { view, depth_view: None };
                if let Err(e) = vello.render(&inside.scene, resources, encoder, target, bindings, options) {
                    eprintln!("rustui: part of a frame was not drawn: {e}");
                }
            }
        });
    }

    fn upload_images(&mut self, ops: &[DrawOp]) {
        for op in ops {
            if let DrawOp::Lens { content, .. } = op {
                self.upload_images(content);
            }
            let DrawOp::Image { image, .. } = op else { continue };
            let id = image.data.id();
            let (gpu, frame, bindings) = (&self.gpu, self.frame, &mut self.bindings);
            let limit = gpu.device.limits().max_texture_dimension_2d;
            let cached = self.images.entry(id).or_insert_with(|| {
                let (pixels, opaque) = premultiplied(image);
                let fits = image.width <= limit && image.height <= limit;
                let size = if fits { (image.width, image.height) } else { (1, 1) };
                let texture = gpu.texture("image", size, wgpu::TextureFormat::Rgba8Unorm, Usage::TEXTURE_BINDING | Usage::COPY_DST);
                let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 4), rows_per_image: None };
                gpu.queue.write_texture(texture.as_image_copy(), &pixels[..(size.0 * size.1 * 4) as usize], layout, texture.size());
                bindings.insert(TextureId(id), texture.create_view(&Default::default()));
                CachedImage { opaque, used: 0 }
            });
            cached.used = frame;
        }
    }
}

/// Whether a font stores its glyphs as pictures, as Apple's and Android's
/// emoji do.
fn has_pictures(font: &[u8], index: u32) -> bool {
    let u16_at = |at: usize| Some(usize::from(u16::from_be_bytes(font.get(at..at + 2)?.try_into().ok()?)));
    let u32_at = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?) as usize);
    let start = if font.starts_with(b"ttcf") { u32_at(12 + 4 * index as usize) } else { Some(0) };
    let Some((start, tables)) = start.and_then(|s| Some((s, u16_at(s + 4)?))) else { return false };
    (0..tables).any(|i| matches!(font.get(start + 12 + 16 * i..start + 16 + 16 * i), Some(b"sbix" | b"CBDT")))
}

/// Pixels as the GPU blends them, and whether all are opaque.
fn premultiplied(image: &ImageData) -> (Vec<u8>, bool) {
    let mut pixels = image.data.data().to_vec();
    if image.alpha_type == ImageAlphaType::AlphaPremultiplied {
        return (pixels, false);
    }
    let mut opaque = true;
    for p in pixels.as_chunks_mut::<4>().0 {
        let a = u16::from(p[3]);
        if a < 255 {
            opaque = false;
            p[..3].iter_mut().for_each(|c| *c = ((u16::from(*c) * a + 127) / 255) as u8);
        }
    }
    (pixels, opaque)
}

/// A clip or opacity layer that has not ended yet.
struct Open<'a> {
    op: &'a DrawOp,
    clip: Rect,
    opacity: f32,
}

/// Shapes and text to be drawn together.
struct Canvas {
    scene: vello_gpu::Scene,
    /// Areas drawn to, in points.
    drawn: Vec<Rect>,
}

impl Canvas {
    fn new(width: u16, height: u16) -> Self {
        Canvas { scene: vello_gpu::Scene::new(width, height), drawn: Vec::new() }
    }
    /// Starts over inside the layers that are open.
    fn begin(&mut self, open: &[Open], scale: f64) {
        self.scene.reset();
        self.drawn.clear();
        open.iter().for_each(|o| self.push(o.op, scale));
    }
    fn end(&mut self, open: &[Open]) {
        open.iter().rev().for_each(|o| self.pop(o.op));
    }
    fn push(&mut self, op: &DrawOp, scale: f64) {
        match op {
            DrawOp::PushClip { path, transform } => {
                let t = Affine::scale(scale) * *transform;
                self.scene.set_transform(t);
                self.scene.push_clip_path(path);
            }
            DrawOp::PushOpacity(a) => self.scene.push_opacity_layer(*a),
            _ => {}
        }
    }
    fn pop(&mut self, op: &DrawOp) {
        match op {
            DrawOp::PushClip { .. } => self.scene.pop_clip(),
            DrawOp::PushOpacity(_) => self.scene.pop_layer(),
            _ => {}
        }
    }

    fn draw(&mut self, op: &DrawOp, scale: f64, clip: Rect, resources: &mut Resources, images: &HashMap<u64, CachedImage>) {
        let cx = &mut self.scene;
        let base = Affine::scale(scale);
        let area = match op {
            DrawOp::Fill { path, brush, transform } => {
                cx.set_transform(base * *transform);
                set_brush(cx, brush);
                cx.fill_path(path);
                transform.transform_rect_bbox(path.control_box())
            }
            DrawOp::FillRect { rect, color, transform } => {
                cx.set_paint(AlphaColor::<Srgb>::new(*color));
                let t = base * *transform;
                match snapped(t, *rect) {
                    Some(r) => {
                        cx.set_transform(Affine::IDENTITY);
                        cx.fill_rect(&r);
                    }
                    None => {
                        cx.set_transform(t);
                        cx.fill_rect(rect);
                    }
                }
                transform.transform_rect_bbox(*rect)
            }
            DrawOp::Stroke { path, width, brush, transform } => {
                cx.set_transform(base * *transform);
                cx.set_stroke(Stroke::new(*width).with_caps(Cap::Butt).with_join(Join::Miter));
                set_brush(cx, brush);
                cx.stroke_path(path);
                transform.transform_rect_bbox(path.control_box().inflate(*width, *width))
            }
            DrawOp::Glyphs { run, color, transform } => {
                let mut t = base * *transform;
                let c = t.as_coeffs();
                if c[1] == 0.0 && c[2] == 0.0 {
                    // Baselines on whole pixels keep horizontal stems sharp.
                    let y = c[3] * run.baseline.1 + c[5];
                    t = t.then_translate((0.0, y.round() - y).into());
                }
                cx.set_transform(t);
                cx.set_paint(AlphaColor::<Srgb>::new(*color));
                let mut b = cx.glyph_run(resources, &run.font).font_size(run.size).hint(false).normalized_coords(&run.coords);
                // Pictures, unlike outlines, are drawn from an atlas only.
                b = b.atlas_cache(has_pictures(run.font.data.data(), run.font.index));
                if run.skew != 0.0 {
                    b = b.glyph_transform(Affine::skew(f64::from(run.skew).to_radians().tan(), 0.0));
                }
                // A glyph the font cannot draw is left blank; the rest still show.
                let _ = b.fill_glyphs(run.glyphs.iter().map(|g| glifo::Glyph { id: g.id, x: g.x, y: g.y }));
                let size = f64::from(run.size);
                let spots = run.glyphs.iter().map(|g| Rect::new(g.x.into(), g.y.into(), g.x.into(), g.y.into()));
                let line = spots.reduce(|a, b| a.union(b)).unwrap_or_default();
                transform.transform_rect_bbox(Rect::new(line.x0 - size * 0.3, line.y0 - size, line.x1 + size * 1.3, line.y1 + size * 0.4))
            }
            DrawOp::Shadow { rect, radius, blur, color, transform } => {
                cx.set_transform(base * *transform);
                cx.set_paint(AlphaColor::<Srgb>::new(*color));
                cx.fill_blurred_rounded_rect(rect, *radius as f32, (*blur * 0.5) as f32);
                transform.transform_rect_bbox(rect.inflate(*blur * 1.5, *blur * 1.5))
            }
            DrawOp::Image { image, rect, transform } => {
                let Some(cached) = images.get(&image.data.id()) else { return };
                cx.set_transform(base * *transform);
                cx.set_paint_transform(
                    Affine::translate(rect.origin().to_vec2())
                        * Affine::scale_non_uniform(rect.width() / image.width as f64, rect.height() / image.height as f64),
                );
                let sampler = ImageSampler { x_extend: Extend::Pad, y_extend: Extend::Pad, quality: ImageQuality::Medium, alpha: 1.0 };
                let source = ImageSource::external_texture(TextureId(image.data.id()), TextureRegion::Full, !cached.opaque);
                cx.set_paint(Image { image: source, sampler });
                cx.fill_rect(rect);
                cx.reset_paint_transform();
                transform.transform_rect_bbox(*rect)
            }
            _ => return,
        };
        let area = area.intersect(clip);
        if area.area() > 0.0 {
            self.drawn.push(area);
        }
    }
}

/// Aligns an upright rectangle to the pixel grid, never thinner than a pixel.
fn snapped(t: Affine, r: Rect) -> Option<Rect> {
    let c = t.as_coeffs();
    if c[1] != 0.0 || c[2] != 0.0 {
        return None;
    }
    let r = t.transform_rect_bbox(r);
    let (x, y) = (r.x0.round(), r.y0.round());
    let size = |a: f64, b: f64, from: f64| if b - a < 1e-6 { 0.0 } else { (b.round() - from).max(1.0) };
    Some(Rect::new(x, y, x + size(r.x0, r.x1, x), y + size(r.y0, r.y1, y)))
}

fn set_brush(cx: &mut vello_gpu::Scene, brush: &Brush) {
    match brush {
        Brush::Solid(c) => cx.set_paint(*c),
        Brush::Gradient(g) => cx.set_paint(g.clone()),
        Brush::Image(_) => cx.set_paint(AlphaColor::<Srgb>::TRANSPARENT),
    }
}

/// An off-screen device for tests, previews and documentation.
pub struct Snapshot {
    pub size: Size,
    pub safe_area: Insets,
    pub scale: f64,
    pub color_scheme: ColorScheme,
    /// The user's language, used if the app is translated into it.
    pub locale: Locale,
    /// Text size, contrast and the like.
    pub accessibility: AccessibilitySettings,
}
impl Default for Snapshot {
    /// The screen of a 6.3-inch iPhone.
    fn default() -> Self {
        Snapshot {
            size: Size::new(402.0, 874.0),
            safe_area: Insets::new(0.0, 62.0, 0.0, 34.0),
            scale: 2.0,
            color_scheme: ColorScheme::Light,
            locale: Locale("en"),
            accessibility: AccessibilitySettings::default(),
        }
    }
}
impl Snapshot {
    /// A host set up like this device, for driving with input before [`Snapshot::png`].
    pub fn host<V: View>(&self, root: impl Fn() -> V + 'static) -> Host {
        let mut host = Host::new(root);
        host.resize(self.size, self.safe_area);
        host.set_color_scheme(self.color_scheme);
        host.set_languages(std::slice::from_ref(&self.locale));
        host.set_accessibility_settings(self.accessibility);
        host.set_display_scale(self.scale);
        host
    }

    /// Draws the host's frame at `time`, and returns its size and RGBA pixels.
    ///
    /// # Panics
    /// If the computer has no GPU, not even one in software.
    pub fn pixels(&self, host: &mut Host, time: f64) -> (u32, u32, Vec<u8>) {
        thread_local! {
            // Never dropped: when the thread ends, what wgpu needs for that is gone.
            static RENDERER: RefCell<Option<ManuallyDrop<Renderer>>> = const { RefCell::new(None) };
        }
        let gpu = Gpu::headless();
        let size = ((self.size.width * self.scale) as u32, (self.size.height * self.scale) as u32);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let target = gpu.texture("snapshot", size, format, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING | Usage::COPY_SRC);
        let (scene, _) = host.frame(time);
        RENDERER.with_borrow_mut(|r| r.get_or_insert_with(|| ManuallyDrop::new(Renderer::new(gpu, format))).render(scene, self.scale, &target));
        (size.0, size.1, read(gpu, &target))
    }

    /// Draws the host's frame at `time` as a PNG.
    ///
    /// # Panics
    /// If the computer has no GPU, not even one in software.
    pub fn png(&self, host: &mut Host, time: f64) -> Vec<u8> {
        let (width, height, pixels) = self.pixels(host, time);
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().and_then(|mut w| w.write_image_data(&pixels)).expect("encoding to memory succeeds");
        out
    }
}

/// Copies a texture's pixels out of the GPU.
fn read(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let row = (texture.width() * 4).next_multiple_of(256);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(row) * u64::from(texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, texture.size());
    gpu.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("the buffer can be read"));
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes its work");
    let data = buffer.slice(..).get_mapped_range().expect("the buffer is mapped");
    data.chunks_exact(row as usize).flat_map(|r| &r[..texture.width() as usize * 4]).copied().collect()
}
