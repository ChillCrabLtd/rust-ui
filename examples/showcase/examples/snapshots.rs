//! Renders the showcase without a window: `cargo run --example snapshots -- <dir>`.

use rustui::Snapshot;
use rustui::geometry::{Point, Vec2};
use rustui::host::Host;
use rustui::resource::Locale;
use rustui::style::ColorScheme;
use rustui::views_api::NavigationStack;
use showcase::resources::ResourcesScreen;
use std::path::Path;

struct Device {
    shot: Snapshot,
    host: Host,
    time: f64,
}
impl Device {
    fn new(scheme: ColorScheme) -> Self {
        Self::with(Snapshot { color_scheme: scheme, ..Snapshot::default() })
    }
    fn with(shot: Snapshot) -> Self {
        let host = shot.host(showcase::Showcase);
        let mut d = Device { shot, host, time: 0.0 };
        d.wait(0.1);
        d
    }
    fn wait(&mut self, seconds: f64) {
        let end = self.time + seconds;
        while self.time < end {
            self.time += 1.0 / 60.0;
            self.host.frame(self.time);
        }
    }
    fn tap(&mut self, x: f64, y: f64) {
        self.host.pointer_down(Point::new(x, y), self.time);
        self.host.pointer_up(Point::new(x, y), self.time + 0.05);
        self.time += 0.05;
    }
    fn scroll(&mut self, by: f64) {
        self.host.wheel(Point::new(200.0, 400.0), Vec2::new(0.0, -by), self.time);
    }
    fn save(&mut self, dir: &Path, name: &str) {
        let png = self.shot.png(&mut self.host, self.time);
        std::fs::write(dir.join(format!("{name}.png")), png).expect("the output directory is writable");
    }
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: snapshots <directory>");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the output directory can be created");
    let tab = |i: usize| (65.5 + 67.7 * i as f64, 815.0);

    let mut d = Device::new(ColorScheme::Light);
    d.save(dir, "home");
    d.tap(200.0, 370.0);
    d.wait(0.1);
    d.save(dir, "push-midway");
    d.wait(1.0);
    d.save(dir, "layout");

    for (scheme, name) in [(ColorScheme::Light, "glass"), (ColorScheme::Dark, "glass-dark")] {
        let mut d = Device::new(scheme);
        d.tap(363.0, 84.0);
        d.wait(1.0);
        d.tap(200.0, 195.0);
        d.wait(1.0);
        d.save(dir, name);
        // A finger on the middle pane, then on the tab bar.
        d.host.pointer_down(Point::new(160.0, 135.0), d.time);
        d.wait(0.5);
        d.host.pointer_cancel();
        d.host.pointer_down(Point::new(tab(0).0, tab(0).1), d.time);
        d.wait(0.1);
        d.host.pointer_move(Point::new(tab(1).0 + 20.0, tab(1).1), d.time);
        d.wait(0.5);
        d.save(dir, &format!("{name}-touched"));
    }

    let mut d = Device::new(ColorScheme::Light);
    d.scroll(100.0);
    d.wait(1.0);
    d.save(dir, "home-scrolled");

    let mut d = Device::new(ColorScheme::Light);
    d.tap(tab(1).0, tab(1).1);
    d.wait(1.0);
    d.save(dir, "controls");
    d.host.pointer_down(Point::new(345.0, 405.0), d.time);
    d.wait(0.4);
    d.save(dir, "toggle-touched");
    d.host.pointer_cancel();
    d.wait(0.5);
    d.scroll(400.0);
    d.wait(1.5);
    d.save(dir, "controls-bottom");
    d.tap(80.0, 660.0);
    d.wait(1.0);
    d.save(dir, "sheet");
    d.tap(200.0, 100.0);
    d.wait(1.0);
    d.tap(100.0, 700.0);
    d.wait(0.5);
    d.save(dir, "alert");

    let mut d = Device::new(ColorScheme::Light);
    d.tap(tab(2).0, tab(2).1);
    d.wait(1.0);
    d.save(dir, "motion");

    let mut d = Device::new(ColorScheme::Dark);
    d.tap(tab(3).0, tab(3).1);
    d.wait(1.0);
    d.save(dir, "settings-dark");
    d.tap(150.0, 480.0);
    d.wait(1.0);
    d.scroll(120.0);
    d.save(dir, "icons-dark");

    // Every language in both appearances, from the same code.
    for (color_scheme, appearance) in [(ColorScheme::Light, "light"), (ColorScheme::Dark, "dark")] {
        for language in ["en", "vi"] {
            for (i, screen) in ["home", "controls", "motion", "settings"].into_iter().enumerate() {
                let mut d = Device::with(Snapshot { color_scheme, locale: Locale(language), ..Snapshot::default() });
                d.tap(tab(i).0, tab(i).1);
                d.wait(1.0);
                d.save(dir, &format!("{language}-{appearance}-{screen}"));
            }
            let shot = Snapshot { color_scheme, locale: Locale(language), ..Snapshot::default() };
            let mut host = shot.host(|| NavigationStack(ResourcesScreen()));
            std::fs::write(dir.join(format!("{language}-{appearance}-resources.png")), shot.png(&mut host, 0.0)).expect("the output directory is writable");
        }
    }
}
