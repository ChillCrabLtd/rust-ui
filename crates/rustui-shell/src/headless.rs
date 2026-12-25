//! Runs the app without a window and draws it, for `cargo rustui snapshot` and
//! `preview`. In debug builds, on computers.
//!
//! The command says in a file what to do, one thing on each line, with tabs
//! between its parts: `out` and a folder for the pictures, `device` and all about
//! it, `preview` and a part of the names, `script` and its steps, `tree` and a
//! format, `views`.

use crate::Root;
use rustui_core::accessibility::AccessibilitySettings;
use rustui_core::geometry::{Insets, Size};
use rustui_core::preview::Preview;
use rustui_core::resource::Locale;
use rustui_core::style::{Color, ColorScheme, DynamicTypeSize, Font};
use rustui_core::view::AnyView;
use rustui_core::views::*;
use rustui_render::Snapshot;
use rustui_render::testing::TestApp;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Default)]
struct Plan {
    out: PathBuf,
    devices: Vec<(String, Snapshot)>,
    preview: Option<String>,
    script: String,
    tree: Option<String>,
    views: bool,
}

fn read(text: &str) -> Option<Plan> {
    let mut plan = Plan::default();
    for line in text.lines() {
        let words: Vec<&str> = line.split('\t').collect();
        match words[..] {
            ["out", folder] => plan.out = folder.into(),
            ["preview", name] => plan.preview = Some(name.into()),
            ["script", script] => plan.script = script.replace("\\\\", "\0").replace("\\n", "\n").replace('\0', "\\"),
            ["tree", format] => plan.tree = Some(format.into()),
            ["views"] => plan.views = true,
            ["device", name, width, height, top, bottom, side, scale, scheme, text, language] => {
                let number = |s: &str| s.parse::<f64>().ok();
                let sizes = [
                    DynamicTypeSize::XSmall,
                    DynamicTypeSize::Small,
                    DynamicTypeSize::Medium,
                    DynamicTypeSize::Large,
                    DynamicTypeSize::XLarge,
                    DynamicTypeSize::XxLarge,
                    DynamicTypeSize::XxxLarge,
                    DynamicTypeSize::Accessibility1,
                    DynamicTypeSize::Accessibility2,
                    DynamicTypeSize::Accessibility3,
                    DynamicTypeSize::Accessibility4,
                    DynamicTypeSize::Accessibility5,
                ];
                let device = Snapshot {
                    size: Size::new(number(width)?, number(height)?),
                    safe_area: Insets::new(number(side)?, number(top)?, number(side)?, number(bottom)?),
                    scale: number(scale)?,
                    color_scheme: if scheme == "dark" { ColorScheme::Dark } else { ColorScheme::Light },
                    locale: Locale(language),
                    accessibility: AccessibilitySettings { dynamic_type_size: *sizes.get(text.parse::<usize>().ok()?)?, ..Default::default() },
                };
                plan.devices.push((name.into(), device));
            }
            _ => return None,
        }
    }
    Some(plan)
}

/// Does what the command asks for, if it does, and ends the process.
pub fn run(root: &Root) {
    let Some(file) = std::env::var_os("RUSTUI_HEADLESS") else { return };
    let plan = std::fs::read_to_string(file).ok().and_then(|t| read(&t));
    let Some(plan) = plan else {
        eprintln!("error: this RustUI and `cargo rustui` do not understand each other; install the command again");
        std::process::exit(2);
    };
    let subjects: Vec<(String, Root)> = match &plan.preview {
        None => vec![("app".into(), root.clone())],
        Some(name) => {
            let all = Preview::named(name).into_iter();
            all.map(|p| (p.name.to_string(), Rc::new(move || AnyView::new(p.view())) as Root)).collect()
        }
    };
    if subjects.is_empty() {
        eprintln!("error: there is no such preview; add one with #[preview] before a function that returns a view");
        std::process::exit(1);
    }
    crate::crash::listen();
    if plan.views {
        rustui_core::inspect::enable();
    }
    let mut failed = false;
    let mut pictures = Vec::new();
    for (subject, root) in &subjects {
        for (device_name, device) in &plan.devices {
            let name = if device_name.is_empty() { subject.clone() } else { format!("{subject}, {device_name}") };
            // A panic in one does not stop the others.
            let done = crate::crash::guard(|| show(&plan, &name, device, root.clone()));
            match done {
                Some(Ok(picture)) => pictures.push(picture),
                Some(Err(e)) => (failed, _) = (true, eprintln!("error: {name}: {e}")),
                None => (failed, _) = (true, eprintln!("error: {name}: it panicked, as shown above")),
            }
        }
    }
    if pictures.len() > 1 {
        let path = plan.out.join("all.png");
        match std::fs::write(&path, sheet(&pictures, plan.devices.len())) {
            Ok(()) => println!("{}", path.display()),
            Err(e) => eprintln!("error: cannot write {}: {e}", path.display()),
        }
    }
    std::process::exit(i32::from(failed));
}

struct Picture {
    name: String,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    scale: f64,
}

fn show(plan: &Plan, name: &str, device: &Snapshot, root: Root) -> Result<Picture, String> {
    let mut app = TestApp::on(device.clone(), move || root());
    // What it looks like then is still worth seeing.
    let result = app.run(&plan.script);
    let (width, height, pixels) = app.pixels();
    let picture = Picture { name: name.into(), width, height, pixels, scale: device.scale };
    let path = plan.out.join(file_name(name));
    std::fs::write(&path, rustui_render::png(width, height, &picture.pixels)).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("{}", path.display());
    match plan.tree.as_deref() {
        Some("json") => println!("{}", app.tree().to_json()),
        Some(_) => print!("{:?}", app.tree()),
        None => {}
    }
    if plan.views {
        print!("{}", app.host.view_tree());
    }
    result.map(|()| picture)
}

/// "Empty list, dark" as `empty-list-dark.png`.
fn file_name(name: &str) -> String {
    let words = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    words.map(str::to_lowercase).collect::<Vec<_>>().join("-") + ".png"
}

/// All pictures side by side with their names, at one pixel for each point.
fn sheet(pictures: &[Picture], columns: usize) -> Vec<u8> {
    const GAP: u32 = 16;
    const TITLE: u32 = 28;
    let small: Vec<(u32, u32, Vec<u8>)> = pictures.iter().map(shrunk).collect();
    let rows: Vec<&[(u32, u32, Vec<u8>)]> = small.chunks(columns.max(1)).collect();
    let width = rows.iter().map(|r| r.iter().map(|p| p.0 + GAP).sum::<u32>() + GAP).max().unwrap_or(1);
    let height = rows.iter().map(|r| r.iter().map(|p| p.1).max().unwrap_or(0) + TITLE + GAP).sum::<u32>() + GAP;
    let mut all = [225u8, 225, 230, 255].repeat((width * height) as usize);
    let mut put = |x: u32, y: u32, (w, h, pixels): &(u32, u32, Vec<u8>)| {
        for row in 0..*h {
            let (from, to) = ((row * w * 4) as usize, (((y + row) * width + x) * 4) as usize);
            let length = (w * 4) as usize;
            all[to..to + length].copy_from_slice(&pixels[from..from + length]);
        }
    };
    let (mut y, mut names) = (GAP, pictures.iter().map(|p| &p.name));
    for row in rows {
        let mut x = GAP;
        for picture in row {
            let name = names.next().cloned().unwrap_or_default();
            put(x, y, &title(name, picture.0, TITLE));
            put(x, y + TITLE, picture);
            x += picture.0 + GAP;
        }
        y += TITLE + GAP + row.iter().map(|p| p.1).max().unwrap_or(0);
    }
    rustui_render::png(width, height, &all)
}
fn title(name: String, width: u32, height: u32) -> (u32, u32, Vec<u8>) {
    let size = Size::new(f64::from(width), f64::from(height));
    let device = Snapshot { size, safe_area: Insets::ZERO, scale: 1.0, ..Snapshot::default() };
    let text = move || {
        let text = Text(name.clone()).font(Font::system(13)).line_limit(1);
        ZStack((Color::rgb(225.0 / 255.0, 225.0 / 255.0, 230.0 / 255.0), text))
    };
    TestApp::on(device, text).pixels()
}
/// At one pixel for each point, each the mean of those it stands for.
fn shrunk(p: &Picture) -> (u32, u32, Vec<u8>) {
    let by = (p.scale.round() as u32).max(1);
    let (width, height) = (p.width / by, p.height / by);
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            for channel in 0..4 {
                let at = |dx: u32, dy: u32| u32::from(p.pixels[(((y * by + dy) * p.width + x * by + dx) * 4 + channel) as usize]);
                let sum: u32 = (0..by * by).map(|i| at(i % by, i / by)).sum();
                out.push((sum / (by * by)) as u8);
            }
        }
    }
    (width, height, out)
}
