//! Accessibility: what VoiceOver says, text sizes, and settings of the system.

use rustui::prelude::*;

#[view]
pub struct AccessScreen {}

impl View for AccessScreen {
    fn body(self) -> impl View {
        ui! {
            List {
                Section {
                    NavigationLink("VoiceOver") { VoiceOverScreen() }
                    NavigationLink("Text size") { TextSizeScreen() }
                    NavigationLink("Look and motion") { LookScreen() }
                    NavigationLink("Direction") { DirectionScreen() }
                    NavigationLink("Numbers and dates") { FormatScreen() }
                }
            }
            .navigationTitle("Accessibility")
        }
    }
}

/// Every modifier for VoiceOver, with its effect written next to it.
#[view]
struct VoiceOverScreen {
    #[state(3)]
    rating: i32,
    #[state(false)]
    archived: bool,
    #[state]
    name: String,
    /// Whether VoiceOver is on the name.
    #[accessibility_focus_state]
    heard: bool,
}

impl View for VoiceOverScreen {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Labels", footer: "The icons have a label, the line below them none.") {
                    HStack(spacing: 20) {
                        Image(systemName: "bolt.fill").accessibilityLabel("Fast charging")
                        Image(systemName: "moon.fill").accessibilityLabel("Sleep").accessibilityValue("8 hours")
                        Circle().fill(.green).frame(width: 14, height: 14).accessibilityLabel("Online")
                    }
                    Text("Only decoration").foregroundStyle(.secondary).accessibilityHidden(true)
                }
                Section("One element", footer: "Read as one: a name, a role and what can be done.") {
                    HStack(spacing: 12) {
                        Image(systemName: "person.fill")
                        VStack(alignment: .leading) {
                            Text("Laura Hill").font(.headline)
                            Text("Designer").font(.subheadline).foregroundStyle(.secondary)
                        }
                        Spacer()
                        if self.archived.get() { Text("Archived").foregroundStyle(.orange) }
                    }
                    .accessibilityElement(children: .combine)
                    .accessibilityAction(named: "Archive") { self.archived.toggle() }
                }
                Section("An adjustable value", footer: "VoiceOver changes it by swiping up and down.") {
                    HStack {
                        Text("Rating")
                        Spacer()
                        HStack(spacing: 4) {
                            for i in 1..=5 {
                                Image(systemName: if i <= self.rating.get() { "star.fill" } else { "star" })
                                    .foregroundStyle(.orange)
                                    .onTapGesture { self.rating = i }
                            }
                        }
                    }
                    .frame(minHeight: 44)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("Rating")
                    .accessibilityValue("{self.rating} of 5")
                    .accessibilityAdjustableAction { |direction|
                        let by = if direction == AccessibilityAdjustmentDirection::Increment { 1 } else { -1 };
                        self.rating.update(|r| *r = (*r + by).clamp(1, 5))
                    }
                }
                Section("Focus and announcements") {
                    TextField("Your name", text: $name).accessibilityFocused($heard).accessibilityIdentifier("name")
                    Button("Check") {
                        if self.name.get().is_empty() {
                            self.heard = true;
                            AccessibilityNotification::Announcement("A name is missing").post();
                        } else {
                            AccessibilityNotification::Announcement("All good").post();
                        }
                    }
                    .accessibilityHint("Goes to the name if it is missing")
                }
            }
            .navigationTitle("VoiceOver")
        }
    }
}

/// Text at every size, and what the user has chosen in Settings.
#[view]
struct TextSizeScreen {
    #[environment]
    size: DynamicTypeSize,
    #[state(3)]
    chosen: i32,
    #[state(false)]
    own: bool,
}

impl View for TextSizeScreen {
    fn body(self) -> impl View {
        let shown = if self.own.get() { DynamicTypeSize::ALL[self.chosen.get() as usize] } else { *self.size };
        ui! {
            Form {
                Section(footer: "Text styles follow the size in Settings, unless a view sets its own.") {
                    LabeledValue("In Settings", format!("{:?}", *self.size))
                    Toggle("Another size here", isOn: $own)
                    if self.own.get() {
                        Stepper(format!("{shown:?}"), value: $chosen, in: 0..=11)
                    }
                }
                TextStyles().dynamicTypeSize(shown)
                Section("Side by side, or stacked") {
                    Contact().dynamicTypeSize(shown)
                }
                Section("At most xxxLarge") {
                    Text("This stops growing").dynamicTypeSize(..=.xxxLarge).dynamicTypeSize(shown)
                }
            }
            .navigationTitle("Text size")
        }
    }
}

/// Rows of their own, so that they can have another text size than the rest.
#[view]
struct TextStyles {}

impl View for TextStyles {
    fn body(self) -> impl View {
        ui! {
            VStack(alignment: .leading, spacing: 8) {
                Text("Large Title").font(.largeTitle)
                Text("Title").font(.title)
                Text("Headline").font(.headline)
                Text("Body")
                Text("Footnote").font(.footnote)
                Text("Fixed at 17 points").font(.system(size: 17)).foregroundStyle(.secondary)
            }
        }
    }
}

/// Puts the button below the name when the text is large.
#[view]
struct Contact {
    #[environment]
    size: DynamicTypeSize,
}

impl View for Contact {
    fn body(self) -> impl View {
        ui! {
            if self.size.is_accessibility_size() {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Laura Hill")
                    Button("Call") {}.buttonStyle(.bordered)
                }
            } else {
                HStack {
                    Text("Laura Hill")
                    Spacer()
                    Button("Call") {}.buttonStyle(.bordered)
                }
            }
        }
    }
}

/// A name and what it is, below each other when the text is large.
#[view]
struct LabeledValue {
    #[environment]
    size: DynamicTypeSize,
    label: LocalizedStringResource,
    value: LocalizedStringResource,
}

impl View for LabeledValue {
    fn body(self) -> impl View {
        ui! {
            Group {
                if self.size.is_accessibility_size() {
                    VStack(alignment: .leading) {
                        Text(self.label.clone())
                        Text(self.value.clone()).foregroundStyle(.secondary)
                    }
                } else {
                    HStack {
                        Text(self.label)
                        Spacer()
                        Text(self.value).foregroundStyle(.secondary)
                    }
                }
            }
            .accessibilityElement(children: .combine)
        }
    }
}

/// Settings that change how things look and move, and what they change here.
#[view]
struct LookScreen {
    #[environment]
    contrast: ColorSchemeContrast,
    #[environment]
    weight: LegibilityWeight,
    #[environment(AccessibilityReduceMotion)]
    still: bool,
    #[environment(AccessibilityReduceTransparency)]
    opaque: bool,
    #[state(false)]
    strong: bool,
    #[state(false)]
    bold: bool,
    #[state(false)]
    calm: bool,
    #[state(false)]
    solid: bool,
    #[state(false)]
    moved: bool,
}

impl View for LookScreen {
    fn body(self) -> impl View {
        let on = |on: bool| LocalizedStringResource(if on { "On" } else { "Off" });
        let calm = self.calm.get() || *self.still;
        ui! {
            Form {
                Section("In Settings") {
                    LabeledValue("Reduce Motion", on(*self.still))
                    LabeledValue("Reduce Transparency", on(*self.opaque))
                    LabeledValue("Increase Contrast", on(*self.contrast == ColorSchemeContrast::Increased))
                    LabeledValue("Bold Text", on(*self.weight == LegibilityWeight::Bold))
                }
                Section("Try them here") {
                    Toggle("Reduce Motion", isOn: $calm)
                    Toggle("Reduce Transparency", isOn: $solid)
                    Toggle("Increase Contrast", isOn: $strong)
                    Toggle("Bold Text", isOn: $bold)
                }
                Section {
                    LookSample(calm, $moved)
                        .environment(AccessibilityReduceMotion, calm)
                        .environment(AccessibilityReduceTransparency, self.solid.get() || *self.opaque)
                        .environment(if self.strong.get() { ColorSchemeContrast::Increased } else { *self.contrast })
                        .environment(if self.bold.get() { LegibilityWeight::Bold } else { *self.weight })
                }
            }
            .navigationTitle("Look and motion")
        }
    }
}

#[view]
struct LookSample {
    calm: bool,
    #[binding]
    moved: bool,
}

impl View for LookSample {
    fn body(self) -> impl View {
        ui! {
            VStack(alignment: .leading, spacing: 14) {
                Text("Some text").font(.headline)
                HStack(spacing: 12) {
                    Text("Red").foregroundStyle(.red)
                    Text("Orange").foregroundStyle(.orange)
                    Text("Green").foregroundStyle(.green)
                    Text("Secondary").foregroundStyle(.secondary)
                }
                ZStack {
                    LinearGradient([Color::INDIGO, Color::PINK, Color::ORANGE], UnitPoint::LEADING, UnitPoint::TRAILING)
                    HStack(spacing: 12) {
                        Text("Glass").padding(14).glassEffect(.regular.interactive(), in: .capsule)
                        Menu("Menu") {
                            Button("Copy", systemImage: "doc.on.doc") {}
                            Button("Share", systemImage: "square.and.arrow.up") {}
                        }
                        .buttonStyle(.glass)
                    }
                }
                .frame(height: 100)
                .clipShape(RoundedRectangle(cornerRadius: 16))
                HStack {
                    if self.moved.get() && !self.calm { Spacer() }
                    Circle().fill(if self.moved.get() { .pink } else { .blue }).frame(width: 30, height: 30).accessibilityHidden(true)
                    if !self.moved.get() || self.calm { Spacer() }
                }
                Button(if self.calm { "Change without moving" } else { "Move" }) { withAnimation(.bouncy) { self.moved.toggle() } }
                    .buttonStyle(.borderedProminent)
            }
        }
    }
}

/// The same views from either side.
#[view]
struct DirectionScreen {
    #[environment]
    direction: LayoutDirection,
    #[state(false)]
    turned: bool,
    #[state(true)]
    on: bool,
    #[state(0.3)]
    value: f64,
    #[state(0)]
    choice: i32,
}

impl View for DirectionScreen {
    fn body(self) -> impl View {
        let from_right = self.turned.get() || *self.direction == LayoutDirection::RightToLeft;
        ui! {
            Form {
                Section(footer: "The whole app turns around in languages such as Arabic and Hebrew.") {
                    Toggle("Right to left", isOn: $turned)
                }
                Section {
                    VStack(alignment: .leading, spacing: 16) {
                        HStack(spacing: 10) {
                            Image(systemName: "list.bullet")
                            Text("Hello, world").font(.headline)
                            Spacer()
                            Image(systemName: "chevron.forward").foregroundStyle(.secondary)
                        }
                        Toggle("Wi-Fi", isOn: $on)
                        Slider(value: $value, in: 0.0..=1.0).accessibilityLabel("Volume")
                        Picker(selection: $choice, options: [(0, "Day"), (1, "Week"), (2, "Month")])
                        ScrollView(.horizontal) {
                            HStack {
                                for i in 1..=12 {
                                    Text("{i}").frame(width: 44, height: 44).background(Circle().fill(Color::BLUE.opacity(0.15)))
                                }
                            }
                        }
                        LinearGradient([Color::BLUE, Color::TEAL], UnitPoint::LEADING, UnitPoint::TRAILING).frame(height: 24).clipShape(Capsule())
                    }
                    .environment(if from_right { LayoutDirection::RightToLeft } else { LayoutDirection::LeftToRight })
                }
            }
            .navigationTitle("Direction")
        }
    }
}

/// The same values in several languages.
#[view]
struct FormatScreen {}

impl View for FormatScreen {
    fn body(self) -> impl View {
        ui! {
            Form {
                for (language, name) in [("en-US", "English"), ("vi", "Vietnamese"), ("de", "German"), ("hi", "Hindi"), ("ar", "Arabic")] {
                    Section(name.to_string()) { Formats().environment(Locale(language)) }
                }
            }
            .navigationTitle("Numbers and dates")
        }
    }
}

#[view]
struct Formats {}

impl View for Formats {
    fn body(self) -> impl View {
        let now = std::time::SystemTime::now();
        ui! {
            VStack(alignment: .leading, spacing: 6) {
                Text("{1234567.891}")
                Text(0.256, format: .percent)
                Text(25000, format: .currency(code: "VND"))
                Text(1234.5, format: .currency(code: "USD"))
                Text(now, format: .dateTime(date: .complete, time: .shortened))
            }
        }
    }
}
