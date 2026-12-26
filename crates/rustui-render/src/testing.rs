//! Uses an app the way a person does, without a window: for tests, and for
//! `cargo rustui snapshot`.
//!
//! ```ignore
//! let mut app = TestApp::new(Counter);
//! app.tap("Add");
//! assert!(app.shows("Count: 1"));
//! app.save("counter.png");
//! ```
//!
//! Views go by their identifier or by what VoiceOver says about them, so a
//! screen that is hard to test is also hard to hear.

use crate::Snapshot;
use rustui_core::accessibility::{AccessibilityAction, AccessibilityNode, AccessibilityTree};
use rustui_core::editing::{Motion, TextEvent};
use rustui_core::geometry::{Edge, Point, Rect, Vec2};
use rustui_core::host::{Host, NextFrame};
use rustui_core::keys::{KeyPress, KeyboardShortcut};
use rustui_core::style::Axis;
use rustui_core::view::View;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

const FRAME: f64 = 1.0 / 60.0;
/// How long to wait for animations that may never end, in seconds of the app.
const PATIENCE: f64 = 5.0;

/// An app without a window. After each step it waits until nothing moves, on a
/// clock of its own that runs as fast as the computer can.
pub struct TestApp {
    /// For all that has no method here.
    pub host: Host,
    device: Snapshot,
    time: f64,
}
type Result<T = ()> = std::result::Result<T, String>;

/// Fails the test at the line that asked for it.
#[track_caller]
fn expect<T>(result: Result<T>) -> T {
    result.unwrap_or_else(|e| panic!("{e}"))
}

impl TestApp {
    /// On a 6.3-inch iPhone.
    pub fn new<V: View>(root: impl Fn() -> V + 'static) -> Self {
        Self::on(Snapshot::default(), root)
    }
    /// On another device, or in another language, appearance or text size.
    pub fn on<V: View>(device: Snapshot, root: impl Fn() -> V + 'static) -> Self {
        let mut app = TestApp { host: device.host(root), device, time: 0.0 };
        app.settle();
        app
    }

    // Looking

    /// The element with this identifier or label.
    pub fn find(&mut self, name: &str) -> Option<AccessibilityNode> {
        self.tree().element(name).cloned()
    }
    /// Whether this text is somewhere on screen, or in what VoiceOver says.
    pub fn shows(&mut self, text: &str) -> bool {
        let has = |n: &&AccessibilityNode| [&n.label, &n.value].iter().any(|t| t.contains(text));
        self.tree().elements().iter().any(has)
    }
    /// What is on screen, in words. Printed, it has a line for each element.
    pub fn tree(&mut self) -> Rc<AccessibilityTree> {
        self.host.accessibility()
    }
    /// The app as a PNG.
    pub fn screenshot(&mut self) -> Vec<u8> {
        self.device.png(&mut self.host, self.time)
    }
    /// The same, as a width, a height and RGBA pixels.
    pub fn pixels(&mut self) -> (u32, u32, Vec<u8>) {
        self.device.pixels(&mut self.host, self.time)
    }
    /// Writes a screenshot to a file.
    #[track_caller]
    pub fn save(&mut self, path: impl AsRef<Path>) {
        expect(std::fs::write(path.as_ref(), self.screenshot()).map_err(|e| format!("cannot write {}: {e}", path.as_ref().display())));
    }

    /// Compares the app with a picture that was approved before, such as
    /// `"tests/pictures/home.png"`. `RUSTUI_UPDATE=1 cargo test` makes or replaces
    /// the pictures, to be looked at before they are kept.
    ///
    /// Computers draw edges and glass a little differently, which is allowed.
    ///
    /// # Panics
    /// If it looks different, and says where to find the new picture.
    #[track_caller]
    pub fn assert_picture(&mut self, path: impl AsRef<Path>) {
        expect(self.compare(path.as_ref()));
    }
    fn compare(&mut self, path: &Path) -> Result {
        let (width, height, pixels) = self.pixels();
        let save = |path: &Path| std::fs::write(path, crate::png(width, height, &pixels)).map_err(|e| format!("cannot write {}: {e}", path.display()));
        if std::env::var_os("RUSTUI_UPDATE").is_some() {
            std::fs::create_dir_all(path.parent().unwrap_or(Path::new(""))).map_err(|e| e.to_string())?;
            return save(path);
        }
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}; RUSTUI_UPDATE=1 cargo test creates it", path.display()))?;
        let problem = match decode(&bytes) {
            Some((w, h, _)) if (w, h) != (width, height) => format!("is {width}×{height} pixels large instead of {w}×{h}"),
            Some((.., expected)) => match difference(&expected, &pixels, width as usize) {
                Some((x, y)) => format!("looks different, for example near {x},{y} (in pixels)"),
                None => return Ok(()),
            },
            None => "cannot be compared, as the approved picture is not an RGBA PNG".into(),
        };
        let new = std::env::temp_dir().join(path.file_name().unwrap_or_default());
        save(&new)?;
        Err(format!("the app {problem}.\n  approved: {}\n  now:      {}\nIf it is right now: RUSTUI_UPDATE=1 cargo test", path.display(), new.display()))
    }

    // Touching

    /// Taps an element, after scrolling to it if it is out of sight.
    #[track_caller]
    pub fn tap(&mut self, name: &str) {
        expect(self.try_tap(name));
    }
    fn try_tap(&mut self, name: &str) -> Result {
        let at = self.reach(name)?;
        self.press(at, 0.05);
        Ok(())
    }
    /// Holds a finger on an element.
    #[track_caller]
    pub fn long_press(&mut self, name: &str, seconds: f64) {
        let at = expect(self.reach(name));
        self.press(at, seconds);
    }
    /// Taps a point of the window.
    pub fn tap_at(&mut self, at: Point) {
        self.press(at, 0.05);
    }
    fn press(&mut self, at: Point, seconds: f64) {
        self.host.pointer_down(at, self.time);
        self.wait(seconds);
        self.host.pointer_up(at, self.time);
        self.settle();
    }
    /// Moves a finger from one place to another, in half a second.
    pub fn drag(&mut self, from: Point, to: Point) {
        const STEPS: u32 = 30;
        self.host.pointer_down(from, self.time);
        self.frame();
        for i in 1..=STEPS {
            self.host.pointer_move(from.lerp(to, f64::from(i) / f64::from(STEPS)), self.time);
            self.frame();
        }
        // At rest, so that nothing is thrown.
        self.wait(0.2);
        self.host.pointer_up(to, self.time);
        self.settle();
    }
    /// Scrolls towards an edge of what is in the middle of the screen, by most
    /// of its height or width.
    pub fn scroll(&mut self, to: Edge) {
        let (size, middle) = (self.device.size, (self.device.size.to_vec2() / 2.0).to_point());
        let by = match to {
            Edge::TOP => Vec2::new(0.0, size.height * 0.6),
            Edge::BOTTOM => Vec2::new(0.0, size.height * -0.6),
            Edge::LEADING => Vec2::new(size.width * 0.8, 0.0),
            _ => Vec2::new(size.width * -0.8, 0.0),
        };
        self.host.wheel(middle, by, self.time);
        self.settle();
    }
    /// Scrolls down until an element is there and in sight.
    #[track_caller]
    pub fn scroll_to(&mut self, name: &str) {
        expect(self.reach(name));
    }
    /// Goes back like the system's gesture or button.
    #[track_caller]
    pub fn go_back(&mut self) {
        expect(self.try_go_back());
    }
    fn try_go_back(&mut self) -> Result {
        let went = self.host.go_back(self.time);
        self.settle();
        if went { Ok(()) } else { Err("there is nothing to go back to".into()) }
    }

    /// Where to touch an element. Lists only have the rows near those in sight,
    /// so a row that is further down has to be looked for.
    fn reach(&mut self, name: &str) -> Result<Point> {
        let before = self.tree();
        let mut last = None;
        for _ in 0..100 {
            let tree = self.tree();
            let Some(n) = tree.element(name) else {
                let page = AccessibilityAction::ScrollPage(Some(Axis::Vertical), true);
                let has_scrolled = tree.elements().iter().rev().any(|n| self.host.perform(n.id, page, self.time).is_some());
                self.settle();
                if has_scrolled { continue } else { break }
            };
            let window = Rect::from_origin_size(Point::ZERO, self.device.size).inset(self.device.safe_area * -1.0);
            let at = n.point.unwrap_or(n.frame.center());
            if window.contains(at) && n.visible_frame().contains(at) {
                return Ok(at);
            }
            // As near as it gets.
            if last == Some(at) {
                return Ok(n.point.unwrap_or(n.visible_frame().center()));
            }
            last = Some(at);
            self.host.perform(n.id, AccessibilityAction::ScrollToVisible, self.time);
            // Then looks again, as something may have moved it meanwhile.
            self.settle();
        }
        Err(format!("there is no {name:?}{} on screen:\n{before:?}", self.similar(&before, name)))
    }
    fn similar(&self, tree: &AccessibilityTree, name: &str) -> String {
        let name = name.to_lowercase();
        let close = |n: &&&AccessibilityNode| {
            let label = n.label.to_lowercase();
            !label.is_empty() && (label.contains(&name) || name.contains(&label))
        };
        tree.elements().iter().find(close).map(|n| format!(", only {:?},", n.label)).unwrap_or_default()
    }

    // Typing

    /// Types into the field that has the focus, one letter after the other.
    #[track_caller]
    pub fn type_text(&mut self, text: &str) {
        expect(self.try_type(text));
    }
    fn try_type(&mut self, text: &str) -> Result {
        if self.host.focused_field().is_none() {
            return Err("no text field has the focus; tap one first".into());
        }
        for c in text.chars() {
            let event = if c == '\n' { TextEvent::Submit } else { TextEvent::Insert(c.into()) };
            self.host.text_event(event, self.time);
            self.frame();
        }
        self.settle();
        Ok(())
    }
    /// Deletes what is before the caret.
    pub fn delete_text(&mut self, count: usize) {
        for _ in 0..count {
            self.host.text_event(TextEvent::Delete(Motion::Left), self.time);
        }
        self.settle();
    }

    // Keys and pointers

    /// Presses the keys of a shortcut, as on an attached keyboard: `"s"` with the
    /// command key, or `KeyboardShortcut::CANCEL_ACTION`.
    #[track_caller]
    pub fn press_keys(&mut self, shortcut: impl Into<KeyboardShortcut>) {
        let shortcut = shortcut.into();
        let press = KeyPress { key: shortcut.key, written: None, modifiers: shortcut.modifiers };
        let used = self.host.key_press(press, self.time);
        self.settle();
        assert!(used, "nothing on screen has the shortcut {shortcut:?}");
    }
    /// Moves the pointer of a trackpad above an element, or away with `None`.
    #[track_caller]
    pub fn hover<'a>(&mut self, name: impl Into<Option<&'a str>>) {
        let at = name.into().map(|n| expect(self.reach(n)));
        self.host.hover(at, self.time);
        self.settle();
    }

    // Waiting

    fn frame(&mut self) -> NextFrame {
        self.time += FRAME;
        self.host.frame(self.time).1
    }
    /// Seconds since the app started, on the clock that `host` is given.
    pub fn time(&self) -> f64 {
        self.time
    }
    /// Waits until nothing moves any more, or for a while if something always
    /// does. All other methods do this after what they do.
    pub fn settle(&mut self) {
        let end = self.time + PATIENCE;
        while self.frame() == NextFrame::Now && self.time < end {}
    }
    /// Lets time go by, for timers and animations. It does not take that long.
    pub fn wait(&mut self, seconds: f64) {
        let end = self.time + seconds;
        while self.time < end {
            self.frame();
        }
    }
    /// Waits for text to appear, for work that really takes time, as on other
    /// threads. Fails after ten seconds.
    #[track_caller]
    pub fn wait_for(&mut self, text: &str) {
        expect(self.try_wait_for(text));
    }
    fn try_wait_for(&mut self, text: &str) -> Result {
        let started = Instant::now();
        while !self.shows(text) {
            if started.elapsed() > Duration::from_secs(10) {
                return Err(format!("{text:?} has not appeared on screen:\n{:?}", self.tree()));
            }
            std::thread::sleep(Duration::from_millis(5));
            self.wait(0.1);
        }
        self.settle();
        Ok(())
    }

    // Scripts

    /// Takes one step of a script:
    ///
    /// ```text
    /// tap "Add"             tap 100,200           hold "Photo"
    /// type "hello"          return                delete 3
    /// scroll down           scroll to "Row 40"    back
    /// wait 1.5              wait for "Done"       expect "Count: 1"
    /// ```
    ///
    /// Several steps are separated by `;` or new lines, and `#` starts a comment.
    pub fn run(&mut self, script: &str) -> Result {
        for step in steps(script) {
            self.step(&step).map_err(|e| format!("{}: {e}", step.join(" ")))?;
        }
        Ok(())
    }
    fn step(&mut self, step: &[String]) -> Result {
        let words: Vec<&str> = step.iter().map(String::as_str).collect();
        let number = |s: &str| s.parse::<f64>().map_err(|_| format!("{s:?} is not a number"));
        match words[..] {
            ["tap", at] if at.split_once(',').is_some_and(|(x, y)| number(x).is_ok() && number(y).is_ok()) => {
                let (x, y) = at.split_once(',').ok_or("two numbers are needed")?;
                self.tap_at(Point::new(number(x)?, number(y)?));
            }
            ["tap", name] => self.try_tap(name)?,
            ["hold", name] => {
                let at = self.reach(name)?;
                self.press(at, 1.0);
            }
            ["type", text] => self.try_type(text)?,
            ["return"] => self.try_type("\n")?,
            ["delete", count] => self.delete_text(number(count)? as usize),
            ["scroll", "to", name] => _ = self.reach(name)?,
            ["scroll", "down"] => self.scroll(Edge::BOTTOM),
            ["scroll", "up"] => self.scroll(Edge::TOP),
            ["scroll", "right"] => self.scroll(Edge::TRAILING),
            ["scroll", "left"] => self.scroll(Edge::LEADING),
            ["back"] => self.try_go_back()?,
            ["wait", "for", text] => self.try_wait_for(text)?,
            ["wait", seconds] => self.wait(number(seconds)?),
            ["expect", text] if self.shows(text) => {}
            ["expect", text] => return Err(format!("{text:?} is not on screen:\n{:?}", self.tree())),
            _ => return Err("this is not a step; there are tap, hold, type, return, delete, scroll, back, wait and expect".into()),
        }
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    (info.color_type == png::ColorType::Rgba).then_some((info.width, info.height, pixels))
}
/// Where two pictures of the same size differ by more than what GPUs do.
///
/// Single pixels say little: an edge may be a fraction of a pixel further. The
/// mean of a small square changes by little then, but not if a letter is gone.
fn difference(a: &[u8], b: &[u8], width: usize) -> Option<(usize, usize)> {
    const SIDE: usize = 8;
    const ALLOWED: u32 = 12;
    let height = a.len() / 4 / width;
    let mean = |pixels: &[u8], x0: usize, y0: usize, channel: usize| {
        let (x1, y1) = ((x0 + SIDE).min(width), (y0 + SIDE).min(height));
        let row = |y: usize| (x0..x1).map(move |x| (y * width + x) * 4 + channel);
        let sum: u32 = (y0..y1).flat_map(row).map(|i| u32::from(pixels[i])).sum();
        sum / ((x1 - x0) * (y1 - y0)) as u32
    };
    let squares = (0..height).step_by(SIDE).flat_map(|y| (0..width).step_by(SIDE).map(move |x| (x, y)));
    let mut squares = squares.filter(|&(x, y)| (0..3).any(|c| mean(a, x, y, c).abs_diff(mean(b, x, y, c)) > ALLOWED));
    squares.next()
}

/// Splits a script into steps and these into words, which can have quotes.
fn steps(script: &str) -> Vec<Vec<String>> {
    let (mut steps, mut words, mut word) = (Vec::new(), Vec::new(), None::<String>);
    let mut chars = script.chars();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => word.get_or_insert_default().extend(chars.next().map(|c| if c == 'n' { '\n' } else { c })),
            c if quoted => word.get_or_insert_default().push(c),
            ';' | '\n' | '#' => {
                words.extend(word.take());
                steps.push(std::mem::take(&mut words));
                if c == '#' {
                    chars.by_ref().find(|c| *c == '\n');
                }
            }
            c if c.is_whitespace() => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    steps.push(words);
    steps.retain(|s| !s.is_empty());
    steps
}

#[cfg(test)]
mod tests {
    #[test]
    fn pictures_may_differ_by_a_shade_but_not_by_a_letter() {
        let white = vec![255; 64 * 64 * 4];
        let with = |size: usize, value: u8| {
            let mut p = white.clone();
            (0..size * size).for_each(|i| p[((20 + i / size) * 64 + 20 + i % size) * 4] = value);
            p
        };
        assert_eq!(super::difference(&white, &white, 64), None);
        assert_eq!(super::difference(&white, &with(30, 250), 64), None);
        assert_eq!(super::difference(&white, &with(1, 0), 64), None);
        assert_eq!(super::difference(&white, &with(6, 0), 64), Some((16, 16)));
    }

    #[test]
    fn scripts_have_quotes_and_comments() {
        let script = "tap \"Add one\"; scroll to \"Row; 4\" # all of it\n\n type \"a \\\"b\\\"\\n\"\n back";
        let steps = super::steps(script);
        assert_eq!(steps, [vec!["tap", "Add one"], vec!["scroll", "to", "Row; 4"], vec!["type", "a \"b\"\n"], vec!["back"]]);
    }
}
