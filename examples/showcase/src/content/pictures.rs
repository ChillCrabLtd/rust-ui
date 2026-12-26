//! Pictures from the network, drawings and icons.

use crate::app_resources::*;
use rustui::prelude::*;

/// A public sample in WebP format, and an address where nothing can ever be.
const PHOTO: &str = "https://www.gstatic.com/webp/gallery/1.webp";
/// Some of the icons that come with the framework.
const ICONS: [&str; 24] = [
    "house",
    "heart.fill",
    "star",
    "bell",
    "camera",
    "phone",
    "envelope",
    "paperplane",
    "map",
    "location",
    "gift",
    "tag",
    "cart",
    "creditcard",
    "chart.bar",
    "book",
    "doc.text",
    "folder",
    "cloud",
    "drop",
    "mic",
    "video",
    "eye",
    "link",
];
const NOWHERE: &str = "https://nowhere.invalid/photo.jpg";

#[view]
pub struct FromTheWeb {
    /// Changes to load again.
    #[state(0)]
    tries: i32,
}

impl View for FromTheWeb {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Loading, loaded or not", footer: "Without a connection, the first one says so as well.") {
                    WebPhoto(PHOTO).id(self.tries.get())
                    WebPhoto(NOWHERE).id(self.tries.get())
                }
                Section("With a placeholder") {
                    HStack(spacing: 12) {
                        for size in [44.0, 64.0, 84.0] {
                            AsyncImage(url: PHOTO) { |image| image.resizable().scaledToFill() } placeholder: { Color(.systemFill) }
                                .frame(width: size, height: size)
                                .clipShape(Circle())
                                .accessibilityLabel("Round photo")
                        }
                    }
                }
                Section {
                    Button("Load again", systemImage: "arrow.clockwise") { self.tries += 1 }
                }
            }
            .navigationTitle("From the web")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct WebPhoto {
    url: &'static str,
}
impl View for WebPhoto {
    fn body(self) -> impl View {
        ui! {
            AsyncImage(url: self.url, transaction: .easeInOut) { |phase|
                match phase {
                    AsyncImagePhase::Success(image) => image.resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 12)).accessibilityLabel("A photo")
                    AsyncImagePhase::Failure(error) => VStack(spacing: 6) {
                        Image(systemName: "photo").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
                        Text("The picture did not load").font(.subheadline.weight(.semibold))
                        Text(error.to_string()).font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity, minHeight: 120)
                    AsyncImagePhase::Empty => ProgressView().frame(maxWidth: .infinity, minHeight: 120)
                }
            }
        }
    }
}

/// A ring from red to yellow, with nothing inside.
fn ring() -> Image {
    const SIDE: i32 = 96;
    let pixel = |i: i32| {
        let (x, y) = (f64::from(2 * (i % SIDE) - SIDE), f64::from(2 * (i / SIDE) - SIDE));
        let away = (x.hypot(y) - 70.0).abs();
        [255, (255 * (i / SIDE) / SIDE) as u8, 40, ((22.0 - away) * 128.0).clamp(0.0, 255.0) as u8]
    };
    Image::from_rgba((0..SIDE * SIDE).flat_map(pixel).collect(), SIDE as u32, SIDE as u32)
}
/// Four by four pixels.
fn checkers() -> Image {
    let pixel = |i: usize| if (i / 4 + i).is_multiple_of(2) { [255, 120, 60, 255] } else { [40, 60, 140, 255] };
    Image::from_rgba((0..16).flat_map(pixel).collect(), 4, 4)
}

#[view]
pub struct Drawings {}

impl View for Drawings {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("An SVG file", footer: "Sharp at every size, with a version for the dark.") {
                    HStack(alignment: .bottom, spacing: 12) {
                        Image(.beach).resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 12))
                        Image(.beach).resizable().scaledToFit().frame(width: 60).clipShape(RoundedRectangle(cornerRadius: 4))
                    }
                }
                Section("Icons of the app", footer: "SVG files in resources/icons, with the size, weight and colour of text.") {
                    HStack(alignment: .firstTextBaseline, spacing: 18) {
                        Image(.crab).font(.body)
                        Image(.crab).font(.title).foregroundStyle(.crab)
                        Image(.crab).font(.largeTitle).foregroundStyle(.pink)
                    }
                    HStack(spacing: 18) {
                        Image(.wave).font(.title.weight(.light)).foregroundStyle(.teal)
                        Image(.wave).font(.title.weight(.black)).foregroundStyle(.teal)
                    }
                    Label("Crab", image: .crab)
                    Button("Wave", image: .wave) {}
                }
                Section("Built-in icons") {
                    LazyVGrid(columns: [GridItem::Adaptive(40.0)], spacing: 14) {
                        ForEach(ICONS) { |name| Image(systemName: name) }
                    }
                    .font(.title2)
                    .foregroundStyle(.teal)
                    .padding(.vertical, 6)
                }
                Section("In the colour of text", footer: "A picture as a template, and small pixels that stay sharp.") {
                    HStack(spacing: 18) {
                        ring().resizable().frame(width: 60, height: 60).accessibilityLabel("In its own colours")
                        ring().renderingMode(.template).resizable().frame(width: 60, height: 60).foregroundStyle(.indigo).accessibilityLabel("In one colour")
                        checkers().interpolation(.none).resizable().frame(width: 60, height: 60).accessibilityLabel("Sharp pixels")
                        checkers().resizable().frame(width: 60, height: 60).accessibilityLabel("Soft pixels")
                    }
                }
                Section("A moving picture") {
                    Image(.ball).accessibilityLabel("A ball that bounces").frame(maxWidth: .infinity)
                }
            }
            .navigationTitle("Drawings and icons")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
