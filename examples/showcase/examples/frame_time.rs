//! Measures how long frames take at an iPhone's resolution:
//! `cargo run --release -p showcase --example frame_time`.

use rustui::geometry::{Point, Vec2};
use rustui::host::Host;
use rustui::render::{Gpu, Renderer, wgpu};
use rustui::{Snapshot, state};
use std::time::{Duration, Instant};

const W: u32 = 1206;
const H: u32 = 2622;

fn measure(name: &str, host: &mut Host, renderer: &mut Renderer, target: &wgpu::Texture, mut step: impl FnMut(&mut Host, f64)) {
    let gpu = Gpu::headless();
    let (mut layout, mut encode, mut draw) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..120 {
        let t = 10.0 + i as f64 / 60.0;
        step(host, t);
        let start = Instant::now();
        let (scene, _) = host.frame(t);
        layout.push(start.elapsed());
        let start = Instant::now();
        renderer.render(scene, 3.0, target);
        encode.push(start.elapsed());
        let start = Instant::now();
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes its work");
        draw.push(start.elapsed());
    }
    let median = |v: &mut Vec<Duration>| {
        v.sort();
        v[v.len() / 2].as_secs_f64() * 1000.0
    };
    println!("{name:<28} layout {:>5.2} ms   encode {:>5.2} ms   GPU {:>5.2} ms", median(&mut layout), median(&mut encode), median(&mut draw));
}

fn main() {
    let device = Snapshot::default();
    let gpu = Gpu::headless();
    println!("{}", gpu.name());
    let format = wgpu::TextureFormat::Bgra8Unorm;
    let mut renderer = Renderer::new(gpu, format);
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let tap = |h: &mut Host, x: f64, y: f64| {
        h.pointer_down(Point::new(x, y), 1.0);
        h.pointer_up(Point::new(x, y), 1.1);
    };
    let mut host = device.host(showcase::Showcase);
    host.frame(0.0);
    measure("home, every body rebuilt", &mut host, &mut renderer, &target, |_, _| state::invalidate());
    measure("home, repaint only", &mut host, &mut renderer, &target, |_, _| state::request_repaint());
    tap(&mut host, 158.0, 815.0);
    host.frame(2.0);
    measure("controls, scrolling", &mut host, &mut renderer, &target, |h, t| h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, (t * 9.0).sin() * 8.0), t));

    let mut host = device.host(showcase::Showcase);
    host.frame(0.0);
    tap(&mut host, 363.0, 84.0);
    host.frame(2.0);
    measure("a page of glass", &mut host, &mut renderer, &target, |_, _| state::request_repaint());

    let mut host = device.host(showcase::Showcase);
    host.frame(0.0);
    host.pointer_down(Point::new(74.0, 815.0), 1.0);
    measure("dragging the tab bar's lens", &mut host, &mut renderer, &target, |h, t| h.pointer_move(Point::new(200.0 + (t * 3.0).sin() * 120.0, 815.0), t));
}
