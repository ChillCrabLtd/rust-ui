//! Resources from the folder next to this file, used the way an app would.

use rustui::Snapshot;
use rustui::host::Host;
use rustui::peniko::ImageData;
use rustui::prelude::*;
use rustui::scene::DrawOp;

rustui::resources!("tests/resources");

fn text(resource: impl Into<LocalizedStringResource>, language: &str) -> String {
    resource.into().resolve(&Locale(language))
}
/// What is drawn, without where it is.
fn glyphs(host: &mut Host) -> Vec<Vec<u32>> {
    let ops = &host.frame(9.0).0.ops;
    ops.iter().filter_map(|op| if let DrawOp::Glyphs { run, .. } = op { Some(run.glyphs.iter().map(|g| g.id).collect()) } else { None }).collect()
}
fn colors(host: &mut Host) -> Vec<[u8; 4]> {
    let ops = &host.frame(9.0).0.ops;
    ops.iter().filter_map(|op| if let DrawOp::Glyphs { color, .. } = op { Some(color.map(|v| (v * 255.0).round() as u8)) } else { None }).collect()
}
fn in_language(language: &str) -> Snapshot {
    Snapshot { locale: Locale(language), ..Snapshot::default() }
}
#[track_caller]
fn shows<V: View>(language: &str, view: impl Fn() -> V + 'static, expected: &'static str) {
    let expected = glyphs(&mut Snapshot::default().host(move || Text(expected.to_string())));
    assert_eq!(glyphs(&mut in_language(language).host(view)), expected);
}

#[test]
fn strings_are_found_by_name_and_by_literal() {
    assert_eq!(text(LocalizedStringResource::GREETING, "en"), "Hello");
    assert_eq!(text(LocalizedStringResource::GREETING, "vi-VN"), "Hello there");
    assert_eq!(text("Settings", "vi"), "Preferences");
    assert_eq!(text("Settings", "en"), "Settings");
    assert_eq!(text("Only English", "vi"), "Only English");
    assert_eq!(text("Not in the catalog", "vi"), "Not in the catalog");
    assert_eq!(text("Settings".to_string(), "vi"), "Settings");
}

#[test]
fn values_are_filled_in_and_counted() {
    let guests = |n: i32, language| text(LocalizedStringResource::guest_count(n), language);
    assert_eq!([0, 1, 2].map(|n| guests(n, "en")), ["Nobody", "1 guest", "2 guests"]);
    assert_eq!([0, 1, 2].map(|n| guests(n, "vi")), ["guests: 0", "guests: 1", "guests: 2"]);

    let n = State::new(21);
    let name = "Ada";
    for (language, expected) in [("en", "Hi Ada, you are 21"), ("vi", "At 21, hi Ada")] {
        shows(language, move || ui! { Text("Hi {name}, you are {n}") }, expected);
    }
    for (n, expected) in [(1, "1 file, one"), (3, "3 files, few"), (5, "5 files, many")] {
        shows("ru", move || ui! { Text("{n} files") }, expected);
    }
    shows("vi", move || ui! { Text("{12.4:.0}% of {name}") }, "Ada: 12%");
    shows("en", || ui! { Text("{1} birds and {2} cats") }, "1 bird and 2 cats");
    shows("vi", || ui! { Text("{1} birds and {2} cats") }, "birds: 1, cats: 2");
    shows("vi", || ui! { Text("{1} of 100%") }, "1 of 100%");
}

#[test]
fn every_place_for_text_is_translated() {
    let translated = "Preferences";
    shows("vi", || ui! { Text(.greeting) }, "Hello there");
    shows("vi", || ui! { Text(.guestCount(4)) }, "guests: 4");
    shows("vi", || ui! { Button("Settings") {} }, translated);
    shows("vi", || ui! { Button(.greeting) {} }, "Hello there");
    shows("vi", || ui! { TextField("Settings", text: Binding::constant(String::new())) }, translated);
    shows("vi", || ui! { Text(if true { .greeting } else { "Settings".into() }) }, "Hello there");
    for screen in [
        || AnyView::new(ui! { NavigationStack { Text("Settings").navigationTitle("Settings") } }),
        || AnyView::new(ui! { TabView { Text("Settings").tabItem("Settings", systemImage: "star") } }),
        || AnyView::new(ui! { List { Section("Settings", footer: "Settings") { Text("Settings") } } }),
        || AnyView::new(ui! { Picker(selection: Binding::constant(0), options: [(0, "Settings"), (1, "Settings")]).pickerStyle(.segmented) }),
        || {
            AnyView::new(ui! {
                Text("Settings").alert("Settings", isPresented: Binding::constant(true), message: "Settings", buttons: [AlertButton::cancel("Settings")])
            })
        },
    ] {
        let mut english = glyphs(&mut in_language("en").host(screen));
        let mut translated_text = glyphs(&mut in_language("vi").host(screen));
        assert!(english.len() > 1 && english.len() == translated_text.len());
        english.dedup();
        translated_text.dedup();
        assert_eq!((english.len(), translated_text.len()), (1, 1));
        assert_ne!(english, translated_text);
    }
}

#[test]
fn titles_from_data_are_not_translated() {
    let screens = |language: &str, title: fn() -> LocalizedStringResource| {
        let content = || Text("x");
        [
            glyphs(&mut in_language(language).host(move || NavigationStack(content().navigation_title(title())))),
            glyphs(&mut in_language(language).host(move || TabView(content().tab_item(title(), "star")))),
            glyphs(&mut in_language(language).host(move || List(Section(title(), content())))),
            glyphs(&mut in_language(language).host(move || content().alert(title(), Binding::constant(true), title(), []))),
        ]
    };
    let data = screens("vi", || "Settings".to_string().into());
    assert_eq!(data, screens("en", || "Settings".into()));
    assert!(data.iter().zip(screens("vi", || "Settings".into())).all(|(a, b)| *a != b));
}

#[view]
struct Card {
    title: LocalizedStringResource,
    #[environment]
    locale: Locale,
}
impl View for Card {
    fn body(self) -> impl View {
        ui! {
            VStack {
                Text(self.title)
                Text("Settings").environment(Locale("en"))
                Text(self.locale.identifier().to_string())
            }
        }
    }
}

#[test]
fn the_language_comes_from_the_system_and_can_be_replaced() {
    let lines = |lines: [&'static str; 3]| glyphs(&mut Snapshot::default().host(move || VStack(lines.map(|l| Text(l.to_string())).to_vec())));
    let mut host = in_language("vi-VN").host(|| ui! { Card("Settings") });
    assert_eq!(glyphs(&mut host), lines(["Preferences", "Settings", "vi-VN"]));
    host.set_languages(&[Locale("fr"), Locale("vi"), Locale("en")]);
    assert_eq!(glyphs(&mut host), lines(["Preferences", "Settings", "vi"]));
    host.set_languages(&[Locale("fr")]);
    assert_eq!(glyphs(&mut host), lines(["Settings", "Settings", "en"]));

    let language = State::new("en");
    let mut host = in_language("ru").host(move || ui! { Card(LocalizedStringResource.greeting).environment(Locale(language.get())) });
    assert_eq!(glyphs(&mut host), lines(["Hello", "Settings", "en"]));
    language.set("vi");
    assert_eq!(glyphs(&mut host), lines(["Hello there", "Settings", "vi"]));
}

#[test]
fn colors_follow_the_appearance() {
    let screen = || {
        ui! {
            VStack {
                Text("a").foregroundStyle(.brand)
                Text("b").foregroundStyle(Color(.brand).opacity(0.5))
                Text("c").foregroundStyle(.paper).environment(ColorScheme::Dark)
                Text("d").foregroundStyle(.brand).environment(ColorScheme::Dark)
            }
        }
    };
    let (light, dark) = ([255, 102, 0, 255], [0, 102, 255, 128]);
    let mut host = Snapshot::default().host(screen);
    assert_eq!(colors(&mut host), [light, [255, 102, 0, 128], [250, 240, 230, 255], dark]);
    host.set_color_scheme(ColorScheme::Dark);
    assert_eq!(colors(&mut host), [dark, [0, 102, 255, 64], [250, 240, 230, 255], dark]);
}

#[test]
fn images_follow_the_appearance_and_the_screen() {
    let image = |host: &mut Host| -> (ImageData, Size) {
        let ops = &host.frame(9.0).0.ops;
        let found = ops.iter().find_map(|op| if let DrawOp::Image { image, rect, .. } = op { Some((image.clone(), rect.size())) } else { None });
        found.expect("the image is drawn")
    };
    let mut host = Snapshot::default().host(|| ui! { Image(.logo) });
    for (scheme, scale, expected) in [
        (ColorScheme::Light, 1.0, 1),
        (ColorScheme::Light, 2.0, 2),
        (ColorScheme::Light, 2.625, 3),
        (ColorScheme::Light, 4.0, 3),
        (ColorScheme::Dark, 3.0, 200),
        (ColorScheme::Dark, 1.0, 200),
    ] {
        host.set_color_scheme(scheme);
        host.set_display_scale(scale);
        let (data, size) = image(&mut host);
        assert_eq!((data.data.data()[0], size), (expected, Size::new(20.0, 10.0)), "{scheme:?} at {scale}");
    }
    let before = image(&mut host).0.data.id();
    rustui::state::invalidate();
    assert_eq!(image(&mut host).0.data.id(), before);
}
