//! Draws a [`Scene`] on the GPU.
//!
//! Shapes and text go through vello_gpu. Glass needs a copy of what is behind
//! it, so a frame is drawn in turns: everything below a pane, then the pane,
//! then what is above it. Panes that do not overlap share a turn.

#[cfg(target_vendor = "apple")]
mod emoji;
mod glass;
mod gpu;
pub mod testing;

pub use gpu::Gpu;
pub use wgpu;

use glass::{Change, Glass, Pane, Placed};
use rustui_core::accessibility::AccessibilitySettings;
use rustui_core::geometry::{Affine, BezPath, Insets, KurboShape, Rect, Size};
use rustui_core::host::Host;
use rustui_core::resource::Locale;
use rustui_core::scene::{DrawOp, Effect, Lens, Scene};
use rustui_core::style::ColorScheme;
use rustui_core::view::View;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use vello_gpu::color::{AlphaColor, Srgb};
use vello_gpu::filter_effects::{EdgeMode, Filter, FilterPrimitive};
use vello_gpu::peniko::{BlendMode, Brush, Compose, Extend, ImageAlphaType, ImageData, ImageQuality, ImageSampler, Mix};
use vello_gpu::{Image, ImageSource, Resources, TargetInit, TextureBindings, TextureId, TextureRegion};
use wgpu::TextureUsages as Usage;

/// Draws scenes to textures of one format.
pub struct Renderer {
    gpu: Gpu,
    format: wgpu::TextureFormat,
    vello: vello_gpu::Renderer,
    resources: Resources,
    /// Not in use.
    canvases: Vec<Canvas>,
    sheets: Vec<Sheet>,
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
/// A texture of the window's size with pictures that were drawn on their own,
/// each where it belongs in the window.
struct Sheet {
    view: wgpu::TextureView,
    /// Areas in use, in pixels.
    taken: Vec<Rect>,
    used: u64,
}
/// Where a sheet's number starts among those of images.
const SHEETS: u64 = u64::MAX - 1024;

struct CachedImage {
    opaque: bool,
    used: u64,
}

impl Renderer {
    /// For textures of this format.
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
            canvases: Vec::new(),
            sheets: Vec::new(),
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
        if self.size != size {
            self.size = size;
            self.canvases.clear();
            (0..self.sheets.len() as u64).for_each(|i| _ = self.bindings.remove(TextureId(SHEETS + i)));
            self.sheets.clear();
            self.picture = None;
        }
        if u16::try_from(size.0).is_err() || u16::try_from(size.1).is_err() {
            return;
        }
        self.frame += 1;
        let ops = &scene.ops[..];
        #[cfg(target_vendor = "apple")]
        let ops = &self.emoji.drawn(ops, scale)[..];
        self.upload_images(ops);

        let target = target.create_view(&Default::default());
        let passes = count_passes(ops);
        self.glass.begin(passes, size, scale);
        // There is one page behind all of them, as a rule.
        let native = ops.iter().find_map(|op| if let DrawOp::Native { backdrop, .. } = op { Some(*backdrop) } else { None });
        self.glass.backdrop = native.unwrap_or_default();
        let direct = passes == 0 || target.texture().usage().contains(Usage::TEXTURE_BINDING);
        let picture = if direct {
            target.clone()
        } else {
            let (gpu, format) = (&self.gpu, self.format);
            let texture = self.picture.get_or_insert_with(|| gpu.texture("picture", size, format, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING));
            texture.create_view(&Default::default())
        };
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.compose(&mut encoder, ops, &picture, true, scale);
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
        self.sheets.iter_mut().for_each(|s| s.taken.clear());
        while self.sheets.last().is_some_and(|s| frame - s.used >= 120) {
            self.sheets.pop();
            bindings.remove(TextureId(SHEETS + self.sheets.len() as u64));
        }
    }

    /// Draws ops over a picture, whose old content does not matter if `first`.
    fn compose(&mut self, encoder: &mut wgpu::CommandEncoder, ops: &[DrawOp], picture: &wgpu::TextureView, mut first: bool, scale: f64) {
        // What is below the glass being gathered, and what is above it.
        let (mut below, mut above) = (self.canvas(), self.canvas());
        let window = self.window(scale);
        let mut open: Vec<Open> = Vec::new();
        let mut waiting: Vec<Placed> = Vec::new();
        // Whether something is in the picture that is not in `below`.
        let mut drawn = !first;
        below.begin(&open, scale);
        // Puts everything so far in the picture.
        macro_rules! draw_below {
            () => {
                if !waiting.is_empty() {
                    self.flush(encoder, picture, &mut first, &below, &waiting);
                    waiting.clear();
                    std::mem::swap(&mut below, &mut above);
                }
                below.end(&open);
                self.flush(encoder, picture, &mut first, &below, &[]);
                drawn = true;
            };
        }
        for op in ops {
            let clip = open.last().map_or(window, |o| o.clip);
            let pane = match op {
                DrawOp::Glass(layer) => Pane::Glass(layer),
                DrawOp::Lens { lens, content } => {
                    draw_below!();
                    let opacity = open.last().map_or(1.0, |o| o.opacity);
                    self.draw_lens(encoder, picture, (lens, clip, opacity), content, scale);
                    below.begin(&open, scale);
                    continue;
                }
                DrawOp::Material { path, material, transform } => {
                    let seen = bounds(op).intersect(clip);
                    let area = pixels(seen, scale).intersect(self.pixels());
                    if seen.area() > 0.0 && area.area() > 0.0 {
                        draw_below!();
                        below.begin(&open, scale);
                        let sheet = self.sheet(encoder, area);
                        self.glass.material(encoder, picture, *material, area, &self.sheets[sheet].view);
                        below.fill_from_sheet(path, Affine::scale(scale) * *transform, sheet);
                        below.drawn.push(seen);
                    }
                    continue;
                }
                DrawOp::Native { .. } => {
                    let area = pixels(bounds(op).intersect(clip), scale).intersect(self.pixels());
                    if area.area() > 0.0 {
                        draw_below!();
                        below.begin(&open, scale);
                        self.cut_out(encoder, picture, op, &open, area, scale);
                    }
                    continue;
                }
                DrawOp::Group { effect, .. } => {
                    let resolved = self.resolve(encoder, op, scale);
                    let op = resolved.as_ref().unwrap_or(op);
                    if matches!(effect, Effect::Blend(_)) && (drawn || !waiting.is_empty()) {
                        // Blending needs what is behind in the same scene.
                        draw_below!();
                        below.begin(&[], scale);
                        let area = pixels(bounds(op).intersect(clip), scale).intersect(self.pixels());
                        if area.area() > 0.0 {
                            let sheet = self.sheet(encoder, area);
                            self.glass.change(encoder, picture, &Change::Keep, area, &self.sheets[sheet].view);
                            below.fill_from_sheet(&area.to_path(0.1), Affine::IDENTITY, sheet);
                        }
                        open.iter().for_each(|o| below.push(o.op, scale));
                    }
                    let canvas = if waiting.is_empty() { &mut below } else { &mut above };
                    canvas.draw(op, scale, clip, &mut self.resources, &self.images);
                    continue;
                }
                DrawOp::ScrollEdge { rect, color, soft, bottom, transform } => {
                    Pane::Edge { rect: transform.transform_rect_bbox(*rect), color: *color, soft: *soft, bottom: *bottom }
                }
                DrawOp::PushClip { path, transform } => {
                    let area = transform.transform_rect_bbox(path.control_box());
                    open.push(Open { clip: clip.intersect(area), opacity: open.last().map_or(1.0, |o| o.opacity), op });
                    if waiting.is_empty() { &mut below } else { &mut above }.push(op, scale);
                    continue;
                }
                DrawOp::PushOpacity(a) => {
                    open.push(Open { clip, opacity: open.last().map_or(1.0, |o| o.opacity) * a, op });
                    if waiting.is_empty() { &mut below } else { &mut above }.push(op, scale);
                    continue;
                }
                DrawOp::Pop => {
                    if let Some(o) = open.pop() {
                        if waiting.is_empty() { &mut below } else { &mut above }.pop(o.op);
                    }
                    continue;
                }
                _ => {
                    let canvas = if waiting.is_empty() { &mut below } else { &mut above };
                    canvas.draw(op, scale, clip, &mut self.resources, &self.images);
                    continue;
                }
            };
            let placed = Placed { pane, clip, opacity: open.last().map_or(1.0, |o| o.opacity) };
            let area = placed.bounds();
            let covers = |r: &Rect| r.intersect(area).area() > 0.0;
            if !waiting.is_empty() && (above.drawn.iter().any(covers) || waiting.iter().any(|p| covers(&p.bounds()))) {
                self.flush(encoder, picture, &mut first, &below, &waiting);
                waiting.clear();
                drawn = true;
                std::mem::swap(&mut below, &mut above);
            }
            if waiting.is_empty() {
                below.end(&open);
                above.begin(&open, scale);
            }
            waiting.push(placed);
        }
        self.flush(encoder, picture, &mut first, &below, &waiting);
        if !waiting.is_empty() {
            self.flush(encoder, picture, &mut first, &above, &[]);
        }
        self.canvases.extend([below, above]);
    }

    fn canvas(&mut self) -> Canvas {
        self.canvases.pop().unwrap_or_else(|| Canvas::new(self.size.0 as u16, self.size.1 as u16))
    }
    fn pixels(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.0.into(), self.size.1.into())
    }
    fn window(&self, scale: f64) -> Rect {
        self.pixels().scale_from_origin(1.0 / scale)
    }

    /// Finds an empty area for a picture, given in pixels.
    fn sheet(&mut self, encoder: &mut wgpu::CommandEncoder, area: Rect) -> usize {
        let free = |s: &Sheet| s.taken.iter().all(|t| t.inflate(2.0, 2.0).intersect(area).area() <= 0.0);
        let at = self.sheets.iter().position(free).unwrap_or_else(|| {
            let texture = self.gpu.texture("sheet", self.size, self.format, Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING);
            let view = texture.create_view(&Default::default());
            self.bindings.insert(TextureId(SHEETS + self.sheets.len() as u64), view.clone());
            self.sheets.push(Sheet { view, taken: Vec::new(), used: 0 });
            self.sheets.len() - 1
        });
        let sheet = &mut self.sheets[at];
        if sheet.taken.is_empty() {
            self.glass.clear(encoder, &sheet.view);
        }
        sheet.taken.push(area);
        sheet.used = self.frame;
        at
    }

    /// Draws what a scene cannot draw by itself, and returns what to draw
    /// instead of `op`, if that is something else.
    fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder, op: &DrawOp, scale: f64) -> Option<DrawOp> {
        let DrawOp::Group { effect, content } = op else { return None };
        if !needs_pictures(op) {
            return None;
        }
        let change = match effect {
            Effect::Color(m) => Some(Change::Color(m.0)),
            Effect::Project(m) => Some(Change::Project(looking_back(m, scale))),
            _ => None,
        };
        let effect = match effect {
            Effect::Mask(mask) => Effect::Mask(self.resolve_all(encoder, mask, scale)),
            effect => effect.clone(),
        };
        if change.is_none() && !content.iter().any(is_pane) {
            return Some(DrawOp::Group { effect, content: self.resolve_all(encoder, content, scale) });
        }
        let window = self.pixels();
        let within = |r: Rect| pixels(r, scale).intersect(window);
        let area = within(all_bounds(content));
        if area.area() <= 0.0 {
            return Some(DrawOp::Group { effect: Effect::Isolate, content: Rc::default() });
        }
        let drawn = self.sheet(encoder, area);
        let view = self.sheets[drawn].view.clone();
        self.compose(encoder, content, &view, false, scale);
        let picture = |sheet: usize, area: Rect| DrawOp::Texture { id: SHEETS + sheet as u64, area: area.scale_from_origin(1.0 / scale) };
        let Some(change) = change else {
            return Some(DrawOp::Group { effect, content: Rc::new(vec![picture(drawn, area)]) });
        };
        let to = within(bounds(op));
        if to.area() <= 0.0 {
            return Some(DrawOp::Group { effect: Effect::Isolate, content: Rc::default() });
        }
        let changed = self.sheet(encoder, to.union(area));
        let target = self.sheets[changed].view.clone();
        self.glass.change(encoder, &view, &change, to, &target);
        Some(picture(changed, to))
    }
    fn resolve_all(&mut self, encoder: &mut wgpu::CommandEncoder, ops: &Rc<Vec<DrawOp>>, scale: f64) -> Rc<Vec<DrawOp>> {
        if ops.iter().any(is_pane) {
            let area = pixels(all_bounds(ops), scale).intersect(self.pixels());
            if area.area() <= 0.0 {
                return Rc::default();
            }
            let sheet = self.sheet(encoder, area);
            let view = self.sheets[sheet].view.clone();
            self.compose(encoder, ops, &view, false, scale);
            return Rc::new(vec![DrawOp::Texture { id: SHEETS + sheet as u64, area: area.scale_from_origin(1.0 / scale) }]);
        }
        if !ops.iter().any(needs_pictures) {
            return ops.clone();
        }
        Rc::new(ops.iter().map(|op| self.resolve(encoder, op, scale).unwrap_or_else(|| op.clone())).collect())
    }

    /// Draws what is below, then the glass over it.
    fn flush(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, first: &mut bool, below: &Canvas, panes: &[Placed]) {
        if *first || !below.drawn.is_empty() {
            let mut options = vello_gpu::RenderOptions::default();
            if !std::mem::take(first) {
                options.target_init = TargetInit::SrcOver;
            }
            let target = vello_gpu::RenderTarget { view: picture, depth_view: None };
            // A scene too complex for the device is dropped rather than fatal.
            if let Err(e) = self.vello.render(&below.scene, &mut self.resources, encoder, target, &self.bindings, options) {
                eprintln!("rustui: part of a frame was not drawn: {e}");
            }
        }
        if !panes.is_empty() {
            self.glass.draw(encoder, picture, panes);
        }
    }

    /// Makes a hole in the picture, which shows what is behind the window's.
    /// Opacity leaves some of the picture there.
    fn cut_out(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, op: &DrawOp, open: &[Open], area: Rect, scale: f64) {
        let DrawOp::Native { size, transform, .. } = op else { return };
        let mut shape = self.canvas();
        let clips = || open.iter().filter(|o| matches!(o.op, DrawOp::PushClip { .. }));
        shape.begin(&[], scale);
        clips().for_each(|o| shape.push(o.op, scale));
        let opacity = open.last().map_or(1.0, |o| o.opacity);
        let fill = DrawOp::FillRect { rect: size.to_rect(), color: [1.0, 1.0, 1.0, opacity], transform: *transform };
        shape.draw(&fill, scale, self.window(scale), &mut self.resources, &self.images);
        clips().for_each(|o| shape.pop(o.op));
        let sheet = self.sheet(encoder, area);
        let view = self.sheets[sheet].view.clone();
        self.flush(encoder, &view, &mut false, &shape, &[]);
        self.glass.change(encoder, &view, &Change::Cut, area, picture);
        self.canvases.push(shape);
    }

    fn draw_lens(&mut self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, placed: (&Lens, Rect, f32), content: &[DrawOp], scale: f64) {
        // What is seen only through it.
        let mut inside = self.canvas();
        inside.begin(&[], scale);
        let clip = self.window(scale);
        let resolved: Vec<Option<DrawOp>> = content.iter().map(|op| self.resolve(encoder, op, scale)).collect();
        inside.draw_all(content.iter().zip(&resolved).map(|(op, new)| new.as_ref().unwrap_or(op)), scale, clip, &mut self.resources, &self.images);
        let (vello, resources, bindings) = (&mut self.vello, &mut self.resources, &self.bindings);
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
        self.canvases.push(inside);
    }

    fn upload_images(&mut self, ops: &[DrawOp]) {
        for op in ops {
            if let DrawOp::Lens { content, .. } | DrawOp::Group { content, .. } = op {
                self.upload_images(content);
            }
            if let DrawOp::Group { effect: Effect::Mask(mask), .. } = op {
                self.upload_images(mask);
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

/// Whether drawing this takes a picture of what is below.
fn is_pane(op: &DrawOp) -> bool {
    match op {
        DrawOp::Glass(_) | DrawOp::Lens { .. } | DrawOp::ScrollEdge { .. } | DrawOp::Material { .. } | DrawOp::Native { .. } => true,
        // Those inside get pictures of their own.
        _ => false,
    }
}
/// Whether something in a group has to be drawn on its own first.
fn needs_pictures(op: &DrawOp) -> bool {
    let DrawOp::Group { effect, content } = op else { return false };
    let any = |ops: &[DrawOp]| ops.iter().any(|op| is_pane(op) || needs_pictures(op));
    match effect {
        Effect::Color(_) | Effect::Project(_) => true,
        Effect::Mask(mask) => any(mask) || any(content),
        _ => any(content),
    }
}
/// At most how many times a scene asks for a pass of its own.
fn count_passes(ops: &[DrawOp]) -> usize {
    let one = |op: &DrawOp| match op {
        DrawOp::Lens { content, .. } => 1 + count_passes(content),
        DrawOp::Group { effect, content } => {
            let inside = count_passes(content) + if let Effect::Mask(mask) = effect { count_passes(mask) } else { 0 };
            inside + usize::from(matches!(effect, Effect::Color(_) | Effect::Project(_) | Effect::Blend(_)))
        }
        op => usize::from(is_pane(op)),
    };
    ops.iter().map(one).sum()
}

/// Whole pixels around an area given in points.
fn pixels(area: Rect, scale: f64) -> Rect {
    // Numbers beyond the window say nothing more.
    let near = Rect::new(-1e5, -1e5, 1e5, 1e5);
    let r = area.intersect(near).scale_from_origin(scale);
    Rect::new(r.x0.floor() - 1.0, r.y0.floor() - 1.0, r.x1.ceil() + 1.0, r.y1.ceil() + 1.0)
}

/// The inverse of a projection in points, as one in pixels.
fn looking_back(m: &[f64; 9], scale: f64) -> [[f32; 4]; 3] {
    let k = |a: usize, b: usize, c: usize, d: usize| m[a] * m[d] - m[b] * m[c];
    let inverse =
        [[k(4, 5, 7, 8), -k(1, 2, 7, 8), k(1, 2, 4, 5)], [-k(3, 5, 6, 8), k(0, 2, 6, 8), -k(0, 2, 3, 5)], [k(3, 4, 6, 7), -k(0, 1, 6, 7), k(0, 1, 3, 4)]];
    let determinant = m[0] * inverse[0][0] + m[1] * inverse[1][0] + m[2] * inverse[2][0];
    // Its last row stays positive in front of the eye.
    let sign = 1.0 / if determinant.abs() < 1e-12 { 1e-12 } else { determinant };
    let v = |i: usize, j: usize| {
        let to_points = if j < 2 { 1.0 / scale } else { 1.0 };
        let to_pixels = if i < 2 { scale } else { 1.0 };
        (inverse[i][j] * sign * to_points * to_pixels) as f32
    };
    std::array::from_fn(|i| [v(i, 0), v(i, 1), v(i, 2), 0.0])
}

fn all_bounds(ops: &[DrawOp]) -> Rect {
    // What a clip leaves of what is in it.
    let mut clips: Vec<Rect> = Vec::new();
    let mut all: Option<Rect> = None;
    let whole = Rect::new(-1e6, -1e6, 1e6, 1e6);
    for op in ops {
        let clip = clips.last().copied().unwrap_or(whole);
        match op {
            DrawOp::PushClip { path, transform } => clips.push(clip.intersect(transform.transform_rect_bbox(path.control_box()))),
            DrawOp::PushOpacity(_) => clips.push(clip),
            DrawOp::Pop => _ = clips.pop(),
            op => {
                let r = bounds(op).intersect(clip);
                if r.area() > 0.0 {
                    all = Some(all.map_or(r, |a| a.union(r)));
                }
            }
        }
    }
    all.unwrap_or_default()
}
/// The area that something is drawn in, in points.
fn bounds(op: &DrawOp) -> Rect {
    match op {
        DrawOp::Fill { path, transform, .. } | DrawOp::Material { path, transform, .. } => transform.transform_rect_bbox(path.control_box()),
        DrawOp::FillRect { rect, transform, .. } | DrawOp::Image { rect, transform, .. } | DrawOp::ScrollEdge { rect, transform, .. } => {
            transform.transform_rect_bbox(*rect)
        }
        // Corners and square ends reach further than half the width.
        DrawOp::Stroke { path, style, transform, .. } => transform.transform_rect_bbox(path.control_box().inflate(style.width * 2.0, style.width * 2.0)),
        DrawOp::Glyphs { run, transform, .. } => {
            let size = f64::from(run.size);
            let spots = run.glyphs.iter().map(|g| Rect::new(g.x.into(), g.y.into(), g.x.into(), g.y.into()));
            let line = spots.reduce(|a, b| a.union(b)).unwrap_or_default();
            transform.transform_rect_bbox(Rect::new(line.x0 - size * 0.3, line.y0 - size, line.x1 + size * 1.3, line.y1 + size * 0.4))
        }
        DrawOp::Shadow { rect, blur, transform, .. } => transform.transform_rect_bbox(rect.inflate(*blur * 1.5, *blur * 1.5)),
        DrawOp::Glass(layer) => layer.bounds(),
        DrawOp::Lens { lens, .. } => lens.bounds(),
        DrawOp::Native { size, transform, .. } => transform.transform_rect_bbox(size.to_rect()),
        DrawOp::Texture { area, .. } => *area,
        DrawOp::Group { effect, content } => {
            let r = all_bounds(content);
            match effect {
                Effect::Isolate | Effect::Blend(_) | Effect::Color(_) => r,
                Effect::Blur(blur) => r.inflate(blur * 3.0, blur * 3.0),
                Effect::Shadow { blur, offset, .. } => r.union((r + *offset).inflate(blur * 3.0, blur * 3.0)),
                Effect::Mask(mask) => r.intersect(all_bounds(mask)),
                Effect::Project(m) => {
                    let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].map(|(x, y)| {
                        // Behind the eye it goes on for ever.
                        let w = (m[6] * x + m[7] * y + m[8]).max(1e-3);
                        ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w)
                    });
                    let first = Rect::from_points(corners[0], corners[1]);
                    first.union(Rect::from_points(corners[2], corners[3]))
                }
            }
        }
        DrawOp::PushClip { .. } | DrawOp::PushOpacity(_) | DrawOp::Pop => Rect::ZERO,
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

    /// Draws ops with their clips and layers.
    fn draw_all<'a>(&mut self, ops: impl Iterator<Item = &'a DrawOp>, scale: f64, clip: Rect, resources: &mut Resources, images: &HashMap<u64, CachedImage>) {
        let mut layers = Vec::new();
        for op in ops {
            match op {
                DrawOp::PushClip { .. } | DrawOp::PushOpacity(_) => {
                    self.push(op, scale);
                    layers.push(op);
                }
                DrawOp::Pop => layers.pop().into_iter().for_each(|o| self.pop(o)),
                _ => self.draw(op, scale, clip, resources, images),
            }
        }
    }

    fn draw(&mut self, op: &DrawOp, scale: f64, clip: Rect, resources: &mut Resources, images: &HashMap<u64, CachedImage>) {
        let cx = &mut self.scene;
        let base = Affine::scale(scale);
        match op {
            DrawOp::Fill { path, brush, transform } => {
                cx.set_transform(base * *transform);
                set_brush(cx, brush);
                cx.fill_path(path);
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
            }
            DrawOp::Stroke { path, style, brush, transform } => {
                cx.set_transform(base * *transform);
                cx.set_stroke(style.clone());
                set_brush(cx, brush);
                cx.stroke_path(path);
            }
            DrawOp::Glyphs { run, color, gradient, transform } => {
                let mut t = base * *transform;
                let c = t.as_coeffs();
                if c[1] == 0.0 && c[2] == 0.0 {
                    // Baselines on whole pixels keep horizontal stems sharp.
                    let y = c[3] * run.baseline.1 + c[5];
                    t = t.then_translate((0.0, y.round() - y).into());
                }
                cx.set_transform(t);
                match gradient {
                    Some(brush) => set_brush(cx, brush),
                    None => cx.set_paint(AlphaColor::<Srgb>::new(*color)),
                }
                let mut b = cx.glyph_run(resources, &run.font).font_size(run.size).hint(false).normalized_coords(&run.coords);
                // Pictures, unlike outlines, are drawn from an atlas only.
                b = b.atlas_cache(has_pictures(run.font.data.data(), run.font.index));
                if run.skew != 0.0 {
                    // To the right above the baseline, which has a smaller y.
                    b = b.glyph_transform(Affine::skew(-f64::from(run.skew).to_radians().tan(), 0.0));
                }
                // A glyph the font cannot draw is left blank; the rest still show.
                let _ = b.fill_glyphs(run.glyphs.iter().map(|g| glifo::Glyph { id: g.id, x: g.x, y: g.y }));
            }
            DrawOp::Shadow { rect, radius, blur, color, transform } => {
                cx.set_transform(base * *transform);
                cx.set_paint(AlphaColor::<Srgb>::new(*color));
                cx.fill_blurred_rounded_rect(rect, *radius as f32, (*blur * 0.5) as f32);
            }
            DrawOp::Image { image, rect, sharp, transform } => {
                let Some(cached) = images.get(&image.data.id()) else { return };
                cx.set_transform(base * *transform);
                cx.set_paint_transform(
                    Affine::translate(rect.origin().to_vec2())
                        * Affine::scale_non_uniform(rect.width() / image.width as f64, rect.height() / image.height as f64),
                );
                let quality = if *sharp { ImageQuality::Low } else { ImageQuality::Medium };
                let sampler = ImageSampler { x_extend: Extend::Pad, y_extend: Extend::Pad, quality, alpha: 1.0 };
                let source = ImageSource::external_texture(TextureId(image.data.id()), TextureRegion::Full, !cached.opaque);
                cx.set_paint(Image { image: source, sampler });
                cx.fill_rect(rect);
                cx.reset_paint_transform();
            }
            DrawOp::Texture { id, area } => {
                let area = area.scale_from_origin(scale);
                self.fill_from_sheet(&area.to_path(0.1), Affine::IDENTITY, (id - SHEETS) as usize);
            }
            DrawOp::Group { effect, content } => {
                let isolated = || (None, None);
                let (blend, filter) = match effect {
                    Effect::Isolate | Effect::Mask(_) => isolated(),
                    Effect::Blend(mode) => (Some(*mode), None),
                    Effect::Blur(blur) => (None, Some(FilterPrimitive::gaussian_blur((blur * scale) as f32, EdgeMode::None))),
                    Effect::Shadow { color, blur, offset } => {
                        let (dx, dy, std_deviation) = ((offset.x * scale) as f32, (offset.y * scale) as f32, (blur * scale) as f32);
                        (None, Some(FilterPrimitive::DropShadow { dx, dy, std_deviation, color: AlphaColor::new(*color), edge_mode: EdgeMode::None }))
                    }
                    // These became pictures.
                    Effect::Color(_) | Effect::Project(_) => return,
                };
                // Blurs are given in pixels.
                cx.set_transform(Affine::IDENTITY);
                cx.push_layer(None, blend, None, None, filter.map(Filter::from_primitive));
                self.draw_all(content.iter(), scale, clip, resources, images);
                if let Effect::Mask(mask) = effect {
                    self.scene.push_blend_layer(BlendMode::new(Mix::Normal, Compose::DestIn));
                    self.draw_all(mask.iter(), scale, clip, resources, images);
                    self.scene.pop_layer();
                }
                self.scene.pop_layer();
            }
            _ => return,
        }
        let area = bounds(op).intersect(clip);
        if area.area() > 0.0 {
            self.drawn.push(area);
        }
    }

    /// Fills a path with what is in the same place on a sheet.
    fn fill_from_sheet(&mut self, path: &BezPath, transform: Affine, sheet: usize) {
        let cx = &mut self.scene;
        cx.set_transform(transform);
        cx.set_paint_transform(transform.inverse());
        let sampler = ImageSampler { x_extend: Extend::Pad, y_extend: Extend::Pad, quality: ImageQuality::Low, alpha: 1.0 };
        let source = ImageSource::external_texture(TextureId(SHEETS + sheet as u64), TextureRegion::Full, true);
        cx.set_paint(Image { image: source, sampler });
        cx.fill_path(path);
        cx.reset_paint_transform();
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
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// In points.
    pub size: Size,
    /// How far the clock, the corners and the like reach into it.
    pub safe_area: Insets,
    /// Pixels for each point.
    pub scale: f64,
    /// Light or dark.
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
        // A picture that is still being decoded would be missing.
        rustui_core::picture::decode_at_once(true);
        let (scene, _) = host.frame(time);
        rustui_core::picture::decode_at_once(false);
        RENDERER.with_borrow_mut(|r| r.get_or_insert_with(|| ManuallyDrop::new(Renderer::new(gpu, format))).render(scene, self.scale, &target));
        (size.0, size.1, read(gpu, &target))
    }

    /// Draws the host's frame at `time` as a PNG.
    ///
    /// # Panics
    /// If the computer has no GPU, not even one in software.
    pub fn png(&self, host: &mut Host, time: f64) -> Vec<u8> {
        let (width, height, pixels) = self.pixels(host, time);
        png(width, height, &pixels)
    }
}
/// Makes a PNG of RGBA pixels.
pub fn png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().and_then(|mut w| w.write_image_data(pixels)).expect("encoding to memory succeeds");
    out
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
