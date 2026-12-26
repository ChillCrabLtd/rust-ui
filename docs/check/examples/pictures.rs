//! Draws the pictures of docs/src/components.md and of the sample apps:
//! `cargo run -p guide-check --example pictures`.

use rustui::platform::{Answer, UrlResponse, set_fetch};
use rustui::prelude::*;
use rustui::view::AnyView;
use rustui::{Snapshot, TestApp, render};
use std::path::{Path, PathBuf};
use std::{fs, thread, time::Duration};

const WIDTH: f64 = 360.0;
const SCALE: f64 = 1.5;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn main() {
    let folder = root().join("docs/src/pictures");
    fs::create_dir_all(&folder).unwrap();
    for (color_scheme, suffix) in [(ColorScheme::Light, ""), (ColorScheme::Dark, "-dark")] {
        for (name, view) in guide_check::COMPONENTS {
            fs::write(folder.join(format!("{name}{suffix}.png")), component(*view, color_scheme)).unwrap();
        }
        let device = || Snapshot { color_scheme, scale: 1.0, ..Snapshot::default() };
        for (name, picture) in [("notes", notes(device())), ("news", news(device())), ("chat", chat(device()))] {
            fs::write(folder.join(format!("app-{name}{suffix}.png")), picture).unwrap();
        }
    }
}

/// A view on a page of its background, which is as high as the view needs.
fn component(view: fn() -> AnyView, color_scheme: ColorScheme) -> Vec<u8> {
    let device = Snapshot { size: Size::new(WIDTH, 800.0), safe_area: Insets::ZERO, scale: SCALE, color_scheme, ..Snapshot::default() };
    let mut app = TestApp::on(device, move || view().padding(16.0).frame(Frame::new().max_height(f64::INFINITY).alignment(Alignment::TOP)));
    let (width, height, pixels) = app.pixels();
    let row = width as usize * 4;
    let is_empty = |y: &usize| pixels[y * row..(y + 1) * row].chunks(4).all(|p| p == &pixels[..4]);
    let space = (16.0 * SCALE) as usize;
    let first = (0..height as usize).find(|y| !is_empty(y)).unwrap_or(0).saturating_sub(space);
    let last = (0..height as usize).rfind(|y| !is_empty(y)).unwrap_or(0).saturating_add(space).min(height as usize);
    render::png(width, (last - first) as u32, &pixels[first * row..last * row])
}

// The apps

fn notes(device: Snapshot) -> Vec<u8> {
    let folder = std::env::temp_dir().join("rustui-pictures");
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let texts = [
        "Books to read\nThe one about lighthouses",
        "Pancakes\nTwo eggs, 200 g of flour, half a litre of milk",
        "Ideas for the garden\nTomatoes by the wall",
        "Trip to the lake\nTickets, a warm coat and a map",
    ];
    for (i, text) in texts.iter().enumerate() {
        fs::write(folder.join(format!("{i}.txt")), text).unwrap();
        // The newest note comes first.
        thread::sleep(Duration::from_millis(20));
    }
    TestApp::on(device, move || notes::App(folder.clone())).screenshot()
}
fn news(device: Snapshot) -> Vec<u8> {
    fn fetch(request: &UrlRequest, answer: Answer) -> Box<dyn FnOnce()> {
        let file = if request.url.contains("wikipedia.org") { "en.json" } else { request.url.rsplit('/').next().unwrap() };
        let data = fs::read(root().join("examples/news/tests/data").join(file)).unwrap();
        answer(Ok((data, UrlResponse { url: request.url.clone(), status_code: 200, headers: Vec::new() })));
        Box::new(|| {})
    }
    set_fetch(fetch);
    let mut app = TestApp::on(device, || news::App(std::env::temp_dir().join("rustui-pictures-news")));
    // Pictures are decoded on other threads.
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(5));
        app.wait(0.05);
    }
    app.screenshot()
}
fn chat(device: Snapshot) -> Vec<u8> {
    let mut app = TestApp::on(device, chat::App);
    app.tap("Crab");
    app.wait(2.0);
    app.screenshot()
}
