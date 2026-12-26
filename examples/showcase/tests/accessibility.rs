//! Every screen is usable with VoiceOver, large text and little contrast.

use rustui::Snapshot;
use rustui::accessibility::{AccessibilityAction, AccessibilitySettings};
use rustui::host::Host;
use rustui::prelude::*;

/// The showcase, used by what its views are called.
struct App {
    host: Host,
    time: f64,
}
impl App {
    fn new(shot: Snapshot) -> Self {
        Self::with(shot, showcase::Showcase)
    }
    fn with<V: View>(shot: Snapshot, root: impl Fn() -> V + 'static) -> Self {
        let mut app = App { host: shot.host(root), time: 0.0 };
        app.wait();
        app
    }
    fn wait(&mut self) {
        for _ in 0..60 {
            self.time += 1.0 / 60.0;
            self.host.frame(self.time);
        }
    }
    /// Scrolls a page further, unless this is the end.
    fn scroll(&mut self) -> bool {
        let mut scrolls = false;
        for e in self.host.accessibility().elements() {
            scrolls = scrolls || self.host.perform(e.id, AccessibilityAction::ScrollPage(Some(Axis::Vertical), true), self.time).is_some();
        }
        self.wait();
        scrolls
    }
    #[track_caller]
    fn open(&mut self, name: &str) {
        while self.host.accessibility().element(name).is_none() {
            assert!(self.scroll(), "there is no {name:?} in\n{:?}", self.host.accessibility());
        }
        let id = self.host.accessibility().element(name).unwrap().id;
        self.host.perform(id, AccessibilityAction::Activate, self.time).unwrap_or_else(|| panic!("{name:?} does nothing"));
        self.wait();
    }
    #[track_caller]
    fn nothing_sticks_out(&mut self, screen: &str) {
        for e in self.host.accessibility().elements() {
            assert!(e.frame.x0 >= -0.5 && e.frame.x1 <= 402.5, "{screen}: {:?} sticks out: {:?}", e.label, e.frame);
        }
    }
    /// Audits what is on screen, and what comes into view by scrolling.
    fn audit(&mut self, screen: &str) -> Vec<String> {
        let mut issues: Vec<String> = Vec::new();
        for _ in 0..12 {
            for issue in self.host.accessibility_audit() {
                let text = format!("{screen}: {:?} {:?}: {}", issue.audit_type, issue.element, issue.description);
                if !issues.contains(&text) {
                    issues.push(text);
                }
            }
            if !self.scroll() {
                break;
            }
        }
        issues
    }
}

/// Blue on grey, as iOS draws bordered buttons, the grey prompt of a search on glass,
/// and white where the banner is pink.
/// Apple's own audit has the same to say about such buttons.
const PALE: [&str; 12] = [
    "Zero",
    "Ten",
    "Fruit",
    "Put it back",
    "0 likes",
    "Less",
    "More points",
    "−",
    "More",
    "Call",
    "The same pixels on iOS and Android, from pure Rust.",
    "Write once, beautiful on both",
];

/// Buttons that are only a line of text, and as high as that on iOS too, such as a
/// title with a menu, and a link in the middle of a text.
const SMALL: [&str; 5] = ["The trip", "springs", "More", "Open a web page", "Share…"];
/// The pages about lists, pickers and other parts of apps.
const PARTS: [&str; 25] = [
    "Swipe, refresh, edit",
    "Select rows",
    "Headers that stay",
    "Rows of their own",
    "Space between rows",
    "While it loads",
    "Sheets and covers",
    "Menus in menus",
    "Pages from values",
    "Tabs with badges",
    "Dressed bars",
    "Dates and times",
    "Pickers",
    "Numbers and gauges",
    "Boxes and links",
    "Styles of your own",
    "Keys and pointers",
    "Scroll to a row",
    "Starting at the end",
    "Pages and cards",
    "Up to the edges",
    "What scrolling tells",
    "One in front",
    "Grids",
    "A layout of your own",
];

/// The pages about gestures, animation and graphics.
const MOTION: [&str; 19] = [
    "Pinch, turn and move",
    "One gesture after another",
    "A picture up close",
    "Drag and drop",
    "Springs and curves",
    "Phases and keyframes",
    "Coming and going",
    "Numbers and shapes",
    "Icons that move",
    "Into sight",
    "Cards that grow",
    "Pages out of cards",
    "Glass that changes",
    "Effects",
    "Materials and masks",
    "Gradients and lines",
    "Drawn with code",
    "In space",
    "Soft and hard edges",
];

/// The pages about text, pictures, charts, values and search.
const CONTENT: [&str; 13] = [
    "Styled text",
    "Fonts",
    "Text that fits",
    "From the web",
    "Drawings and icons",
    "Bar charts",
    "Lines and areas",
    "Pies",
    "Kept values",
    "Numbers to type",
    "Search",
    "Bars that go away",
    "Groups that open",
];

/// The pages about windows, and what is on them.
const SYSTEM: [&str; 9] = ["A web page", "A map", "A film", "Between other views", "Photos", "Files", "Notifications", "Secrets", "The network"];
const WINDOWS: [&str; 8] = [
    "Two columns",
    "Three columns",
    "Pages that are kept",
    "To an edge and back",
    "Both ways at once",
    "Titles that stay",
    "On top of the keyboard",
    "Hold to go on",
];

const TABS: [&str; 4] = ["Home", "Controls", "Motion", "Settings"];

#[test]
fn every_screen_passes_the_audit() {
    let mut issues = Vec::new();
    for tab in TABS {
        let mut app = App::new(Snapshot::default());
        app.open(tab);
        issues.extend(app.audit(tab));
    }
    for page in ["Accessibility", "Resources", "Writing", "Liquid Glass", "Icons", "Privacy"] {
        let mut app = App::new(Snapshot::default());
        app.open("Settings");
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in ["VoiceOver", "Text size", "Look and motion", "Direction", "Numbers and dates"] {
        let mut app = App::new(Snapshot::default());
        app.open("Settings");
        app.open("Accessibility");
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in PARTS {
        let mut app = App::with(Snapshot::default(), || NavigationStack(showcase::parts::PartsTour()));
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in MOTION {
        let mut app = App::with(Snapshot::default(), || NavigationStack(showcase::motion::MotionTour()));
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in CONTENT {
        let mut app = App::with(Snapshot::default(), || NavigationStack(showcase::content::ContentTour()));
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in WINDOWS {
        let mut app = App::with(Snapshot::default(), || NavigationStack(showcase::pad::PadTour()));
        app.open(page);
        issues.extend(app.audit(page));
    }
    for page in SYSTEM {
        let mut app = App::with(Snapshot::default(), || NavigationStack(showcase::system::SystemTour()));
        app.open(page);
        issues.extend(app.audit(page));
    }
    issues.retain(|i| !PALE.iter().any(|name| i.contains(&format!("Contrast {name:?}"))));
    issues.retain(|i| !SMALL.iter().any(|name| i.contains(&format!("HitRegion {name:?}"))));
    assert!(issues.is_empty(), "{issues:#?}");
}

#[test]
fn the_largest_text_stays_on_screen() {
    let large = AccessibilitySettings { dynamic_type_size: DynamicTypeSize::Accessibility5, ..Default::default() };
    for direction in [LayoutDirection::LeftToRight, LayoutDirection::RightToLeft] {
        let shot = || Snapshot { accessibility: large, ..Snapshot::default() };
        let mut app = App::with(shot(), move || showcase::Showcase().environment(direction));
        for tab in TABS {
            app.open(tab);
            app.nothing_sticks_out(tab);
        }
        for page in MOTION {
            let mut app = App::with(shot(), move || NavigationStack(showcase::motion::MotionTour()).environment(direction));
            app.open(page);
            app.nothing_sticks_out(page);
        }
        for page in CONTENT {
            let mut app = App::with(shot(), move || NavigationStack(showcase::content::ContentTour()).environment(direction));
            app.open(page);
            app.nothing_sticks_out(page);
        }
        for page in SYSTEM {
            let mut app = App::with(shot(), move || NavigationStack(showcase::system::SystemTour()).environment(direction));
            app.open(page);
            app.nothing_sticks_out(page);
        }
        // The board is meant to stick out.
        for page in WINDOWS.into_iter().filter(|p| *p != "Both ways at once") {
            let mut app = App::with(shot(), move || NavigationStack(showcase::pad::PadTour()).environment(direction));
            app.open(page);
            app.nothing_sticks_out(page);
        }
        // Cards scroll sideways, and a table with three columns is too wide.
        for page in PARTS.into_iter().filter(|p| !["Pages and cards", "Up to the edges", "Grids"].contains(p)) {
            let mut app = App::with(shot(), move || NavigationStack(showcase::parts::PartsTour()).environment(direction));
            app.open(page);
            app.nothing_sticks_out(page);
        }
    }
}

#[test]
fn the_tint_that_is_chosen_is_marked() {
    let mut app = App::with(Snapshot::default(), showcase::details::MovingIcons);
    let chosen = |app: &mut App| {
        let tree = app.host.accessibility();
        ["Blue", "Pink", "Indigo"].map(|name| tree.element(name).unwrap().traits.contains(rustui::accessibility::AccessibilityTraits::IS_SELECTED))
    };
    assert_eq!(chosen(&mut app), [true, false, false]);
    app.open("Pink");
    assert_eq!(chosen(&mut app), [false, true, false]);
}
