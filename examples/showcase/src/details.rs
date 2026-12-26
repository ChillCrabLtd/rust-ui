//! Smaller things that many apps need somewhere: space in lists, placeholders,
//! edges that content goes under, what is in front, and attached keyboards.

use crate::app_resources::*;
use rustui::prelude::*;

// Lists

/// Rows as cards of their own, sections closer together, and a background.
#[view]
pub struct RowSpacing {
    #[state(10.0)]
    rows: f64,
    #[state(0)]
    sections: usize,
    #[state(true)]
    colorful: bool,
    #[state(false)]
    plain: bool,
}

impl View for RowSpacing {
    fn body(self) -> impl View {
        let spacing = [ListSectionSpacing::DEFAULT, ListSectionSpacing::COMPACT, ListSectionSpacing::custom(4)][self.sections.get()];
        let style = if self.plain.get() { ListStyle::PLAIN } else { ListStyle::INSET_GROUPED };
        ui! {
            List {
                Section("Space") {
                    Slider(value: $rows, in: 0.0..=24.0) { Text("Between rows") }
                    Picker(selection: $sections, options: [(0, "Default"), (1, "Compact"), (2, "4 points")]).pickerStyle(.segmented)
                    Toggle("A colour behind the list", isOn: $colorful)
                    Toggle("Plain style", isOn: $plain)
                }
                Section { Text("Milk"); Text("Bread"); Text("Eggs") }
                Section(footer: "This section keeps its distance.") { Text("Apart") }.listSectionSpacing(60)
                Section("Later") { Text("Tea") }
            }
            .listStyle(style)
            .listRowSpacing(self.rows.get())
            .listSectionSpacing(spacing)
            .scrollContentBackground(if self.colorful.get() { .hidden } else { .automatic })
            .background(LinearGradient(colors: [.yellow.opacity(0.18), .pink.opacity(0.08)], startPoint: .top, endPoint: .bottom))
            .navigationTitle("Space between rows")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Shapes in place of what is not there yet, or not for everybody.
#[view]
pub struct Placeholders {
    #[state(true)]
    loading: bool,
    #[state(false)]
    private: bool,
}

impl View for Placeholders {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Loading", footer: "Texts and pictures become shapes that are as large.") {
                    ForEach([("Lan", "Photos from the trip"), ("Minh", "Lunch on Friday?"), ("Hoa", "The new design")], id: |m| m.0) { |(name, subject)|
                        Contact(name, subject)
                    }
                    .redacted(reason: if self.loading.get() { .placeholder } else { [] })
                    Toggle("Still loading", isOn: $loading)
                }
                Section("Private", footer: "Only what is marked as private is hidden.") {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Balance").foregroundStyle(.secondary)
                        Text("12 345 678 đ").font(.title.bold()).privacySensitive()
                    }
                    .redacted(reason: if self.private.get() { .privacy } else { [] })
                    Toggle("Somebody is looking", isOn: $private)
                }
            }
            .navigationTitle("While it loads")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Contact {
    name: String,
    subject: String,
    #[environment]
    reasons: RedactionReasons,
}

impl View for Contact {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 12) {
                Image(systemName: "person.fill").font(.title).foregroundStyle(.teal)
                VStack(alignment: .leading, spacing: 2) {
                    Text(self.name).font(.headline)
                    Text(self.subject).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                if self.reasons.is_empty() { Text("New").font(.caption.bold()).foregroundStyle(.green).unredacted() }
            }
        }
    }
}

// Scrolling

/// Cards that leave at the edge of the screen, and bars that content goes under.
#[view]
pub struct Edges {
    #[state(true)]
    clipped: bool,
}

impl View for Edges {
    fn body(self) -> impl View {
        let colors = [Color::PINK, Color::ORANGE, Color::TEAL, Color::INDIGO, Color::GREEN];
        ui! {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Text("Cards start at the margin and leave at the edge.").padding(.horizontal, 20)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 14) {
                            ForEach(0..5) { |i|
                                RoundedRectangle(cornerRadius: 22).fill(colors[i].gradient()).frame(width: 150, height: 100)
                                    .overlay(Text("{i + 1}").font(.title.bold()).foregroundStyle(.black))
                                    .shadow(color: .black.opacity(0.35), radius: 8, y: 6)
                            }
                        }
                    }
                    .safeAreaPadding(.horizontal, 20)
                    .scrollClipDisabled(!self.clipped.get())
                    Toggle("Shadows end at the frame", isOn: $clipped).padding(.horizontal, 20).padding(.top, 8)
                    Text("A bar can be at every side.").padding(.horizontal, 20)
                    ScrollView {
                        VStack(spacing: 8) {
                            ForEach(1..=12) { |i| Text("Line {i}").frame(maxWidth: .infinity, minHeight: 36).background(.quaternarySystemFill, in: .rect(cornerRadius: 8)) }
                        }
                    }
                    .safeAreaInset(edge: .leading, alignment: .top) {
                        VStack(spacing: 12) {
                            Image(systemName: "pencil"); Image(systemName: "trash"); Image(systemName: "folder")
                        }
                        .padding(12)
                        .background(.tertiarySystemFill, in: .capsule)
                    }
                    .frame(height: 220)
                    .padding(.horizontal, 20)
                }
                .padding(.vertical, 16)
            }
            .navigationTitle("Up to the edges")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// How far a page has scrolled and why, and a way back to the top.
#[view]
pub struct Telling {
    #[state]
    far: bool,
    #[state(0)]
    percent: i32,
    #[state]
    phase: ScrollPhase,
    #[state(ScrollPosition::default())]
    position: ScrollPosition,
}

impl View for Telling {
    fn body(self) -> impl View {
        let phase = match self.phase.get() {
            ScrollPhase::Idle => "At rest",
            ScrollPhase::Interacting => "Under a finger",
            ScrollPhase::Decelerating => "Slowing down",
            ScrollPhase::Animating => "Moved by code",
        };
        ui! {
            VStack(spacing: 0) {
                HStack {
                    Text(phase)
                    Spacer()
                    Text("{self.percent} %").monospacedDigit()
                }
                .font(.headline)
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                ProgressView(value: f64::from(self.percent.get()) / 100.0)
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(1..=60) { |i| Text("Row {i}").frame(maxWidth: .infinity, minHeight: 44) }
                    }
                }
                .scrollPosition($position)
                .onScrollGeometryChange(for: i32) { |g|
                    let room = g.content_size.height - g.container_size.height;
                    (g.content_offset.y / room.max(1.0) * 100.0).round().clamp(0.0, 100.0) as i32
                } action: { |_, percent| self.percent = percent }
                .onScrollGeometryChange(for: bool) { |g| g.content_offset.y > 300.0 } action: { |_, far|
                    withAnimation(.smooth) { self.far = far }
                }
                .onScrollPhaseChange { |_, phase| self.phase = phase }
            }
            .overlay(alignment: .bottomTrailing) {
                if self.far.get() {
                    Button("To the top", systemImage: "arrow.up") {
                        withAnimation(.smooth) { self.position.update(|p| p.scroll_to_edge(Edge::TOP)) }
                    }
                    .buttonStyle(.glass)
                    .padding(20)
                    .transition(.scale.combined(with: .opacity))
                }
            }
            .navigationTitle("What scrolling tells")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Layers

/// A hand of cards: the one that is tapped comes to the front.
#[view]
pub struct InFront {
    #[state(1)]
    front: usize,
}

impl View for InFront {
    fn body(self) -> impl View {
        let cards = [("Tea", Color::GREEN), ("Coffee", Color::BROWN), ("Juice", Color::ORANGE), ("Water", Color::BLUE)];
        ui! {
            VStack(spacing: 40) {
                Text("Tap a card to put it in front.").foregroundStyle(.secondary)
                HStack(spacing: -60) {
                    ForEach(0..4) { |i|
                        let (name, color) = cards[i];
                        let is_front = self.front.get() == i;
                        Button { withAnimation(.bouncy) { self.front = i } } label: {
                            Text(name).font(.title3.bold()).foregroundStyle(.black)
                                .frame(width: 120, height: 170, alignment: .topLeading)
                                .padding(12)
                                .background(color.gradient(), in: .rect(cornerRadius: 22))
                                .shadow(color: .black.opacity(0.3), radius: 6, y: 3)
                        }
                        .buttonStyle(.plain)
                        .scaleEffect(if is_front { 1.08 } else { 0.94 })
                        .zIndex(if is_front { 1.0 } else { 0.0 })
                        .accessibilityAddTraits(if is_front { .isSelected } else { AccessibilityTraits::default() })
                    }
                }
                .frame(maxWidth: .infinity)
            }
            .padding(.vertical, 30)
            .frame(maxHeight: .infinity, alignment: .top)
            .navigationTitle("One in front")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Icons that move for a moment or for as long as something goes on, in the tint
/// that is chosen for all of the page.
#[view]
pub struct MovingIcons {
    #[state(2)]
    likes: i32,
    #[state(0)]
    saved: i32,
    #[state(false)]
    listening: bool,
    #[state(false)]
    working: bool,
    #[state(0)]
    tint: i32,
    #[state(0.6)]
    volume: f64,
}

impl View for MovingIcons {
    fn body(self) -> impl View {
        let tint = [Color::BLUE, Color::PINK, Color::INDIGO][self.tint.get() as usize];
        ui! {
            List {
                Section("Once", footer: "Tap quickly: every tap has its turn.") {
                    Button { self.likes += 1 } label: {
                        LabeledContent("Likes") {
                            HStack { Text("{self.likes}"); Image(systemName: "heart.fill").foregroundStyle(.tint).symbolEffect(.bounce, value: self.likes.get()) }
                        }
                    }
                    Button { self.saved += 1 } label: {
                        LabeledContent("Saved") {
                            HStack { Text("{self.saved}"); Image(systemName: "bookmark.fill").foregroundStyle(.tint).symbolEffect(.bounce.down, value: self.saved.get()) }
                        }
                    }
                }
                Section("On and on", footer: "They come to rest by themselves when you switch them off.") {
                    Toggle(isOn: $listening) { Label("Listening", systemImage: "mic.fill").symbolEffect(.pulse, isActive: self.listening.get()) }
                    Toggle(isOn: $working) { Label("Working", systemImage: "gearshape.fill").symbolEffect(.rotate, isActive: self.working.get()) }
                }
                Section("The tint", footer: "Whatever is drawn in the tint follows it.") {
                    Picker("Tint", selection: $tint) { Text("Blue").tag(0); Text("Pink").tag(1); Text("Indigo").tag(2) }
                        .pickerStyle(.segmented).controlSize(.large)
                    Label { Text("A view as an icon") } icon: { Circle().fill(.tint).frame(width: 24, height: 24) }
                    Slider(value: $volume) { Text("Volume") }
                }
            }
            .buttonStyle(.plain)
            .tint(tint)
            .navigationTitle("Icons that move")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Bars

/// A second line under the title, a menu that the title opens, and a coloured bar.
#[view]
pub struct DressedBar {
    #[state(4)]
    stops: usize,
    #[state(false)]
    large: bool,
    #[state(false)]
    always: bool,
    #[state(false)]
    dark: bool,
}

impl View for DressedBar {
    fn body(self) -> impl View {
        ui! {
            List {
                Section(footer: "Tap a small title to open its menu.") {
                    Toggle("A large title", isOn: $large)
                }
                Section("The bar", footer: "Its colour shows once something is under it, or always.") {
                    Toggle("Always coloured", isOn: $always)
                    Toggle("Dark glass and white text", isOn: $dark)
                }
                Section("Icons in a text") {
                    ForEach([("Small", ImageScale::SMALL), ("Medium", ImageScale::MEDIUM), ("Large", ImageScale::LARGE)], id: |s| s.0) { |(name, scale)|
                        HStack { Text(name); Spacer(); Image(systemName: "star.fill").foregroundStyle(.orange).imageScale(scale).accessibilityHidden(true) }
                    }
                }
                Section("Stops") { ForEach(1..=self.stops.get()) { |i| Text("Stop {i}") } }
            }
            .navigationTitle("The trip")
            .navigationSubtitle("{self.stops} stops")
            .navigationBarTitleDisplayMode(if self.large.get() { .large } else { .inline })
            .toolbarTitleMenu {
                Button("Add a stop", systemImage: "plus") { self.stops += 1 }
                Button("Remove a stop", systemImage: "trash", role: .destructive) { self.stops.set(self.stops.get().max(1) - 1) }
            }
            .toolbarBackground(.bar, for: .navigationBar)
            .toolbarBackgroundVisibility(if self.always.get() { .visible } else { .automatic }, for: .navigationBar)
            .toolbarColorScheme(self.dark.get().then_some(ColorScheme::Dark), for: .navigationBar)
        }
    }
}

// Attached keyboards and trackpads

#[view]
pub struct Keyboards {
    #[state(0)]
    saved: i32,
    #[state(0)]
    zoom: i32,
    #[state(false)]
    grid: bool,
    #[state(false)]
    sheet: bool,
    #[state("Nothing")]
    pointed: &'static str,
}

impl View for Keyboards {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Keys", footer: "With a keyboard attached. Tapping does the same.") {
                    LabeledContent("⌘ S") { Button("Save") { self.saved += 1 }.keyboardShortcut("s") }
                    LabeledContent("⇧ ⌘ S") { Button("Save a copy") { self.saved += 10 }.keyboardShortcut("s", modifiers: [.command, .shift]) }
                    LabeledContent("⌘ +") { Button("Larger") { self.zoom += 1 }.keyboardShortcut("+") }
                    LabeledContent("⌘ −") { Button("Smaller") { self.zoom -= 1 }.keyboardShortcut("-") }
                    Toggle("⌘ G", isOn: $grid).keyboardShortcut("g")
                    LabeledContent("⌘ N") { Button("Open a sheet") { self.sheet = true }.keyboardShortcut("n") }
                    LabeledContent("Saved", value: "{self.saved}")
                    LabeledContent("Size", value: "{self.zoom}")
                }
                Section("Pointer", footer: "With a trackpad or a mouse. Fingers do not hover.") {
                    HStack(spacing: 30) {
                        Text("Highlight").padding(10).hoverEffect(.highlight).onHover { |on| self.point("Highlight", on) }
                        Text("Lift").padding(10).background(.yellow.opacity(0.4), in: .rect(cornerRadius: 10)).hoverEffect(.lift).onHover { |on| self.point("Lift", on) }
                    }
                    LabeledContent("The pointer is on") { Text(self.pointed.get()) }
                }
            }
            .sheet(isPresented: $sheet) { KeySheet() }
            .navigationTitle("Keys and pointers")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
impl Keyboards {
    fn point(&self, name: &'static str, on: bool) {
        if on {
            self.pointed.set(name);
        } else if self.pointed.get() == name {
            self.pointed.set("Nothing");
        }
    }
}

/// While it is open the keys of the page behind it do nothing.
#[view]
struct KeySheet {
    #[environment]
    dismiss: Dismiss,
}

impl View for KeySheet {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 20) {
                Text("Return and Escape close it.").font(.headline)
                HStack(spacing: 16) {
                    Button("Cancel") { self.dismiss.call() }.keyboardShortcut(.cancelAction).buttonStyle(.bordered)
                    Button("Done") { self.dismiss.call() }.keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
                }
            }
            .presentationDetents([.height(200)])
            .presentationBackground(.yellow)
            .presentationCornerRadius(24)
        }
    }
}
