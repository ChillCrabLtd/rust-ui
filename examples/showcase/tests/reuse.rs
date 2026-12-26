//! Updating only what changed must look the same as building everything again.

use rustui::Snapshot;
use rustui::geometry::{KurboShape, Point, Rect, Size, Vec2};
use rustui::host::Host;
use rustui::prelude::NavigationStack;
use rustui::scene::{DrawOp, Effect};
use rustui::style::ColorScheme;

#[derive(Clone, Copy, Debug)]
enum Input {
    Tap(f64, f64),
    Hold(f64, f64),
    Drag(Point, Vec2),
    Wheel(f64),
    Keyboard(f64),
    Scheme(ColorScheme),
    Wait,
}

/// Numbers that look random and are the same every time.
struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn point(&mut self) -> Point {
        Point::new(self.below(402) as f64, self.below(874) as f64)
    }
    fn input(&mut self) -> Input {
        match self.below(20) {
            // The tab bar and the navigation bar are small, but matter most.
            0..3 => Input::Tap(40.0 + self.below(5) as f64 * 80.0, 815.0),
            3 => Input::Tap(38.0, 84.0),
            4 => Input::Tap(300.0 + self.below(80) as f64, 84.0),
            5..12 => {
                let p = self.point();
                Input::Tap(p.x, p.y)
            }
            12 => {
                let p = self.point();
                Input::Hold(p.x, p.y)
            }
            13 => Input::Drag(self.point(), Vec2::new(self.below(300) as f64 - 150.0, self.below(300) as f64 - 150.0)),
            14 => Input::Drag(Point::new(5.0, 400.0), Vec2::new(300.0, 0.0)),
            15..18 => Input::Wheel(self.below(900) as f64 - 450.0),
            18 => Input::Keyboard(self.below(2) as f64 * 300.0),
            _ if self.below(3) == 0 => Input::Scheme(if self.below(2) == 0 { ColorScheme::Dark } else { ColorScheme::Light }),
            _ => Input::Wait,
        }
    }
}

/// Whether an operation draws outside the window. Lists build a few rows that
/// are not visible yet, and how many depends on what was updated when.
fn is_outside(op: &DrawOp) -> bool {
    let area = match op {
        DrawOp::Fill { path, transform, .. } => transform.transform_rect_bbox(path.bounding_box()),
        DrawOp::Stroke { path, style, transform, .. } => transform.transform_rect_bbox(path.bounding_box().inflate(style.width, style.width)),
        DrawOp::FillRect { rect, transform, .. } | DrawOp::Image { rect, transform, .. } => transform.transform_rect_bbox(*rect),
        // A line of text and what may stick out of it.
        DrawOp::Glyphs { run, transform, .. } => {
            let (x, y, width) = run.baseline;
            transform.transform_rect_bbox(Rect::new(x, y - f64::from(run.size), x + width, y + f64::from(run.size) * 0.4))
        }
        // A sheet that has left the screen may go a frame later.
        DrawOp::Glass(layer) => layer.bounds(),
        _ => return false,
    };
    area.x1 <= 0.0 || area.y1 <= 0.0 || area.x0 >= 402.0 || area.y0 >= 874.0
}

fn describe(ops: &[DrawOp], out: &mut Vec<String>) {
    for op in ops.iter().filter(|op| !is_outside(op)) {
        let line = match op {
            DrawOp::Fill { path, brush, transform } => format!("fill {:?} {brush:?} {transform:?}", path.elements()),
            DrawOp::FillRect { rect, color, transform } => format!("rect {rect:?} {color:?} {transform:?}"),
            DrawOp::Stroke { path, style, brush, transform } => format!("stroke {:?} {style:?} {brush:?} {transform:?}", path.elements()),
            DrawOp::Glyphs { run, color, gradient, transform } => format!("text {:?} {} {color:?} {gradient:?} {transform:?}", run.glyphs, run.size),
            DrawOp::Shadow { rect, radius, blur, color, transform } => format!("shadow {rect:?} {radius} {blur} {color:?} {transform:?}"),
            DrawOp::Image { rect, transform, .. } => format!("image {rect:?} {transform:?}"),
            DrawOp::PushClip { path, transform } => format!("clip {:?} {transform:?}", path.elements()),
            DrawOp::PushOpacity(a) => format!("opacity {a}"),
            DrawOp::Pop => "pop".into(),
            DrawOp::Glass(layer) => format!("{layer:?}"),
            DrawOp::ScrollEdge { rect, color, soft, bottom, transform } => format!("scroll edge {rect:?} {color:?} {soft} {bottom} {transform:?}"),
            DrawOp::Material { path, material, transform } => format!("material {:?} {material:?} {transform:?}", path.elements()),
            DrawOp::Texture { .. } => unreachable!("only the renderer makes these"),
            DrawOp::Group { effect, content } => {
                let mut inside = Vec::new();
                describe(content, &mut inside);
                if inside.is_empty() {
                    continue;
                }
                out.append(&mut inside);
                match effect {
                    Effect::Isolate => "group".into(),
                    Effect::Blur(radius) => format!("blur {radius}"),
                    Effect::Shadow { color, blur, offset } => format!("shadow of group {color:?} {blur} {offset:?}"),
                    Effect::Blend(mode) => format!("blend {mode:?}"),
                    Effect::Mask(mask) => {
                        describe(mask, out);
                        "mask".into()
                    }
                    Effect::Color(matrix) => format!("{matrix:?}"),
                    Effect::Project(matrix) => format!("project {matrix:?}"),
                }
            }
            DrawOp::Native { size, transform, .. } => format!("native {size:?} {transform:?}"),
            DrawOp::Lens { lens, content } => {
                describe(content, out);
                format!("{lens:?}")
            }
        };
        // A layer with nothing visible in it is not visible either.
        if line == "pop" && out.last().is_some_and(|l| l.starts_with("opacity") || l.starts_with("clip")) {
            out.pop();
        } else {
            out.push(line);
        }
    }
}

#[derive(Clone, Copy)]
enum Screen {
    App,
    Data,
    Parts,
    Motion,
    Content,
    Windows,
    System,
    /// Columns on an iPad.
    Wide,
}

/// Plays the inputs, and returns what every frame drew.
fn play(inputs: Vec<Input>, screen: Screen, reuse: bool) -> Vec<Vec<String>> {
    // Hosts on the same thread share the focus, so each gets its own.
    let run = move || {
        let wide = Snapshot { size: Size::new(1032.0, 874.0), ..Snapshot::default() };
        let device = if let Screen::Wide = screen { wide } else { Snapshot::default() };
        let mut h = match screen {
            Screen::App => device.host(showcase::Showcase),
            Screen::Windows => device.host(|| NavigationStack(showcase::pad::PadTour())),
            Screen::System => device.host(|| NavigationStack(showcase::system::SystemTour())),
            Screen::Wide => device.host(showcase::pad::MailApp),
            Screen::Content => device.host(|| NavigationStack(showcase::content::ContentTour())),
            Screen::Data => device.host(|| NavigationStack(showcase::data::DataTour())),
            Screen::Motion => device.host(|| NavigationStack(showcase::motion::MotionTour())),
            Screen::Parts => device.host(|| NavigationStack(showcase::parts::PartsTour())),
        };
        if !reuse {
            h.reuse_nothing();
        }
        let mut t = 0.0;
        let mut frames = Vec::new();
        let mut advance = |h: &mut Host, t: &mut f64, count: usize| {
            for _ in 0..count {
                *t += 1.0 / 30.0;
                let mut out = Vec::new();
                describe(&h.frame(*t).0.ops, &mut out);
                frames.push(out);
            }
        };
        advance(&mut h, &mut t, 1);
        for input in inputs {
            match input {
                Input::Tap(x, y) => {
                    h.pointer_down(Point::new(x, y), t);
                    advance(&mut h, &mut t, 1);
                    h.pointer_up(Point::new(x, y), t);
                }
                Input::Hold(x, y) => {
                    h.pointer_down(Point::new(x, y), t);
                    advance(&mut h, &mut t, 20);
                    h.pointer_up(Point::new(x, y), t);
                }
                Input::Drag(from, by) => {
                    h.pointer_down(from, t);
                    for i in 1..=5 {
                        advance(&mut h, &mut t, 1);
                        h.pointer_move(from + by * (f64::from(i) / 5.0), t);
                    }
                    h.pointer_up(from + by, t);
                }
                Input::Wheel(by) => h.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, by), t),
                Input::Keyboard(height) => h.set_keyboard_height(height),
                Input::Scheme(scheme) => h.set_color_scheme(scheme),
                Input::Wait => advance(&mut h, &mut t, 25),
            }
            advance(&mut h, &mut t, 4);
        }
        frames
    };
    std::thread::spawn(run).join().expect("the app survives any input")
}

#[test]
fn reusing_views_changes_nothing_on_screen() {
    compare(Screen::App);
}
#[test]
fn neither_does_it_for_data_and_long_lists() {
    showcase::data::STEADY.store(true, std::sync::atomic::Ordering::Relaxed);
    compare(Screen::Data);
}

#[test]
fn nor_for_what_the_system_brings() {
    compare(Screen::System);
}

#[test]
fn nor_for_lists_sheets_and_the_other_parts() {
    compare(Screen::Parts);
}

#[test]
fn nor_for_gestures_animation_and_graphics() {
    showcase::data::STEADY.store(true, std::sync::atomic::Ordering::Relaxed);
    compare(Screen::Motion);
}

#[test]
fn nor_for_text_pictures_charts_and_search() {
    compare(Screen::Content);
}

#[test]
fn nor_for_scrolling_typing_and_holding() {
    compare(Screen::Windows);
}
#[test]
fn nor_for_columns_side_by_side() {
    compare(Screen::Wide);
}

/// Whether two operations are the same but for how sums of heights were rounded,
/// which depends on the order in which they were added.
fn looks_same(a: &str, b: &str) -> bool {
    let in_number = |c: char| c.is_ascii_digit() || ".-e".contains(c);
    let equal = |(a, b): (&str, &str)| a == b || a.parse::<f64>().ok().zip(b.parse::<f64>().ok()).is_some_and(|(a, b)| (a - b).abs() < 1e-6);
    // What is between the numbers has to be the same.
    a == b || {
        a.chars().filter(|c| !in_number(*c)).eq(b.chars().filter(|c| !in_number(*c))) && a.split(|c| !in_number(c)).zip(b.split(|c| !in_number(c))).all(equal)
    }
}

fn compare(screen: Screen) {
    let number = |name: &str, default: u64| std::env::var(name).map_or(default, |n| n.parse().expect("a number"));
    let first = number("FIRST", 1);
    for seed in first..first + number("SEEDS", 20) {
        let mut random = Random(seed * 0x9E37_79B9);
        let inputs: Vec<Input> = (0..40).map(|_| random.input()).collect();
        let (a, b) = (play(inputs.clone(), screen, true), play(inputs.clone(), screen, false));
        for (i, (a, b)) in a.iter().zip(&b).enumerate() {
            if let Some(at) = (0..a.len().max(b.len())).find(|k| !a.get(*k).zip(b.get(*k)).is_some_and(|(a, b)| looks_same(a, b))) {
                // Around the first difference, as paths are long.
                let same = a.get(at).zip(b.get(at)).map_or(0, |(a, b)| a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count());
                let show = |ops: &[String]| {
                    let part = |o: &String| o.chars().skip(same.saturating_sub(60)).take(400).collect();
                    ops.iter().skip(at).take(4).map(part).collect::<Vec<String>>().join("\n    ")
                };
                panic!("seed {seed}, frame {i}, operation {at}:\n reused\n    {}\n fresh\n    {}\n{inputs:?}", show(a), show(b));
            }
        }
    }
}
