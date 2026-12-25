//! The API for the tests of apps, on an app that has a bit of everything.

use rustui::prelude::*;
use rustui::{Snapshot, TestApp};
use std::time::Duration;

#[view]
struct Notes {
    #[state(vec!["Milk".to_string()])]
    notes: Vec<String>,
    #[state]
    draft: String,
    #[state]
    loaded: bool,
}
impl View for Notes {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                List {
                    TextField("New note", text: $draft).onSubmit {
                        let text = self.draft.get();
                        self.notes.update(|n| n.push(text));
                        self.draft = "";
                    }
                    Text("{self.notes.get().len()} notes")
                    if self.loaded.get() { Text("Loaded") }
                    for i in 0..80 { NavigationLink("Row {i}") { Text("Page {i}") } }
                }
                .navigationTitle("Notes")
                .task {
                    self.loaded = detached(|| {
                        std::thread::sleep(Duration::from_millis(30));
                        true
                    })
                    .await;
                }
            }
        }
    }
}

#[test]
fn an_app_is_used_like_by_a_person() {
    let mut app = TestApp::new(Notes);
    assert!(app.shows("1 notes") && !app.shows("Page"));
    app.wait_for("Loaded");
    app.tap("New note");
    app.type_text("Bread\n");
    assert!(app.shows("2 notes"));
    // This row is not there until the list has scrolled.
    assert!(app.find("Row 60").is_none());
    app.tap("Row 60");
    assert!(app.shows("Page 60"));
    app.go_back();
    assert!(app.find("Row 60").is_some());
    for _ in 0..4 {
        app.scroll(Edge::TOP);
    }
    assert!(app.find("Row 60").is_none());
}

#[test]
fn a_script_does_the_same() {
    let mut app = TestApp::new(Notes);
    app.run("tap \"New note\"; type \"Bread\"; return; expect \"2 notes\"\nscroll down; tap \"Row 60\" # far away\nexpect \"Page 60\"; back").unwrap();
    let error = app.run("tap \"Ro 7\"").unwrap_err();
    assert!(error.starts_with("tap Ro 7: there is no \"Ro 7\""), "{error}");
    let error = app.run("type \"x\"").unwrap_err();
    assert!(error.contains("no text field has the focus"), "{error}");
    assert!(app.run("jump").unwrap_err().contains("not a step"));
    assert!(app.run("wait 0.5; expect \"Nothing\"").unwrap_err().contains("\"Nothing\" is not on screen"));
}

#[test]
#[should_panic = "there is no \"Row\", only \"Row 0\", on screen"]
fn a_missing_element_is_explained() {
    TestApp::new(Notes).tap("Row");
}

#[test]
fn pictures_have_the_size_of_the_device() {
    let device = Snapshot { size: Size::new(100.0, 50.0), safe_area: Insets::ZERO, color_scheme: ColorScheme::Dark, ..Snapshot::default() };
    let mut app = TestApp::on(device, || Text("Hi"));
    let (width, height, pixels) = app.pixels();
    assert_eq!((width, height, pixels.len()), (200, 100, 80_000));
    assert_eq!(pixels[..4], [0, 0, 0, 255]);
}

#[preview]
fn no_notes() -> impl View {
    ui! { Text("Nothing here") }
}
#[preview("Some notes")]
fn some() -> impl View {
    Notes()
}

#[cfg(debug_assertions)]
#[test]
fn previews_are_found_by_name() {
    use rustui::preview::Preview;
    assert_eq!(Preview::all().iter().map(|p| p.name).collect::<Vec<_>>(), ["No notes", "Some notes"]);
    let found = Preview::named("some");
    assert_eq!(found.len(), 1);
    assert!(TestApp::new(|| found_view("some")).shows("1 notes"));
    fn found_view(name: &str) -> impl View {
        Preview::named(name)[0].view()
    }
}

#[cfg(debug_assertions)]
#[test]
fn an_app_is_described_for_people_and_programs() {
    #[view]
    struct Counter {
        #[state(1)]
        count: i32,
        #[state]
        secret: Secret,
    }
    // Has no `Debug`.
    #[derive(Clone, Default)]
    struct Secret;
    impl View for Counter {
        fn body(self) -> impl View {
            let _ = self.secret.get();
            ui! { Button("Add \"{self.count}\"") { self.count += 1 }.accessibilityHint("Goes up") }
        }
    }
    rustui::inspect::enable();
    let mut app = TestApp::new(Counter);
    app.tap("Add \"1\"");
    let views = app.host.view_tree();
    assert!(views.contains("Counter  ") && views.contains("  count: 2  secret: ?  (ran 2 times)\n"), "{views}");
    let json = app.tree().to_json();
    assert!(json.starts_with(r#"[{"kind":"element","label":"Add \"2\"","hint":"Goes up","traits":["is_button"],"frame":["#), "{json}");
    assert!(json.ends_with("]}]"), "{json}");
}

#[test]
fn a_button_with_several_texts_is_found_by_the_first() {
    let mut app = TestApp::new(|| {
        ui! {
            VStack {
                Button {} label: { VStack { Text("Windows") Text("Columns on iPad") } }
                Button("Windows of glass") {}
            }
        }
    });
    assert_eq!(app.find("Windows").unwrap().label, "Windows, Columns on iPad");
    assert!(app.find("Window").is_none() && app.find("Columns on iPad").is_none());
}
