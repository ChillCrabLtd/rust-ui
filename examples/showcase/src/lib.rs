//! A tour of rustui, and the app used to check it on devices.

pub mod access;
pub mod content;
pub mod data;
pub mod details;
mod glass;
pub mod motion;
pub mod pad;
pub mod parts;
pub mod resources;
pub mod system;
pub mod writing;

use glass::{GlassTour, SearchScreen};
use rustui::prelude::*;

rustui::app!(Showcase());
rustui::resources!();

#[view]
pub struct Showcase {
    #[state(0)]
    tab: usize,
    #[state(false)]
    dark: bool,
    /// Whether something plays above the tab bar.
    #[state(false)]
    player: bool,
}

impl View for Showcase {
    fn body(self) -> impl View {
        ui! {
            TabView(selection: $tab) {
                HomeScreen().tabItem("Home", systemImage: "house.fill")
                ControlsScreen().tabItem("Controls", systemImage: "square.grid.2x2")
                NavigationStack { motion::MotionTour() }.tabItem("Motion", systemImage: "bolt.fill")
                SettingsScreen($dark, $player).tabItem("Settings", systemImage: "gearshape")
                Tab(role: .search) { NavigationStack { SearchScreen() } }
            }
            .tabBarMinimizeBehavior(.onScrollDown)
            .tabViewBottomAccessory(isEnabled: self.player.get()) { NowPlaying() }
            .tabViewStyle(.sidebarAdaptable)
            .preferredColorScheme(self.dark.get().then_some(ColorScheme::Dark))
        }
    }
}

/// Sits above the tab bar, and beside it once that has folded.
#[view]
struct NowPlaying {
    #[state(true)]
    playing: bool,
}

impl View for NowPlaying {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 12) {
                Image(systemName: "music.note").foregroundStyle(.pink)
                Text("Now playing").font(.subheadline.weight(.semibold)).lineLimit(1)
                Spacer()
                Button { self.playing.toggle() } label: {
                    Image(systemName: if self.playing.get() { "pause.fill" } else { "play.fill" })
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 18)
        }
    }
}

// Home: cards, navigation and counters

#[derive(Clone, PartialEq)]
struct Topic {
    title: &'static str,
    subtitle: &'static str,
    icon: &'static str,
    color: Color,
}
impl Identifiable for Topic {
    type Id = &'static str;
    fn id(&self) -> &'static str {
        self.title
    }
}

fn topics() -> Vec<Topic> {
    vec![
        Topic { title: "Layout", subtitle: "Parents propose, children choose", icon: "square.grid.2x2", color: Color::BLUE },
        Topic { title: "State", subtitle: "Views follow their data", icon: "arrow.clockwise", color: Color::ORANGE },
        Topic { title: "Lists", subtitle: "100 000 rows, built lazily", icon: "list.bullet", color: Color::GREEN },
    ]
}

fn data_topic() -> Topic {
    Topic { title: "Data", subtitle: "Only what changed runs again", icon: "bolt.fill", color: Color::PURPLE }
}

fn parts_topic() -> Topic {
    Topic { title: "Parts", subtitle: "Lists, sheets, dates, grids and more", icon: "square.grid.2x2.fill", color: Color::PINK }
}

fn content_topic() -> Topic {
    Topic { title: "Content", subtitle: "Styled text, pictures, charts and search", icon: "doc.text", color: Color::TEAL }
}

fn windows_topic() -> Topic {
    Topic { title: "Windows", subtitle: "Columns on iPad, and where you left off", icon: "sidebar.leading", color: Color::INDIGO }
}

fn system_topic() -> Topic {
    Topic { title: "System", subtitle: "Web pages, photos, files and notices", icon: "gearshape", color: Color::GRAY }
}

#[view]
struct HomeScreen {}

impl View for HomeScreen {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        Banner()
                        Text("Explore").font(.title2.bold())
                        ForEach(topics()) { |topic|
                            NavigationLink(TopicCard(topic.clone())) {
                                TopicScreen(topic.clone())
                            }
                            .buttonStyle(.plain)
                        }
                        NavigationLink(TopicCard(data_topic())) { data::DataTour() }
                            .buttonStyle(.plain)
                        NavigationLink(TopicCard(parts_topic())) { parts::PartsTour() }
                            .buttonStyle(.plain)
                        NavigationLink(TopicCard(content_topic())) { content::ContentTour() }
                            .buttonStyle(.plain)
                        NavigationLink(TopicCard(windows_topic())) { pad::PadTour() }
                            .buttonStyle(.plain)
                        NavigationLink(TopicCard(system_topic())) { system::SystemTour() }
                            .buttonStyle(.plain)
                        CounterCard("Counter")
                    }
                    .padding(16)
                }
                .navigationTitle("RustUI")
                .toolbar {
                    NavigationLink(Image(systemName: "bell")) { Text("Nothing new.").navigationTitle("Inbox") }
                    NavigationLink(Image(systemName: "sparkles")) { GlassTour() }
                }
            }
        }
    }
}

#[view]
struct Banner {}

impl View for Banner {
    fn body(self) -> impl View {
        ui! {
            VStack(alignment: .leading, spacing: 6) {
                Text(.bannerTitle).font(.title3.bold())
                Text(.bannerText)
                    .font(.subheadline)
                    .opacity(0.9)
            }
            .foregroundStyle(.white)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(20)
            .background {
                RoundedRectangle(cornerRadius: 20)
                    .fill(LinearGradient([Color::INDIGO, Color::PURPLE, Color::PINK], UnitPoint::TOP_LEADING, UnitPoint::BOTTOM_TRAILING))
            }
            .shadow(color: .purple.opacity(0.35), radius: 16, y: 8)
        }
    }
}

#[view]
struct TopicCard {
    topic: Topic,
}

impl View for TopicCard {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 14) {
                Image(systemName: self.topic.icon)
                    .font(.system(size: 22, weight: .semibold))
                    .foregroundStyle(.white)
                    .frame(width: 46, height: 46)
                    .background(RoundedRectangle(cornerRadius: 11).fill(self.topic.color))
                VStack(alignment: .leading, spacing: 2) {
                    Text(self.topic.title).font(.headline)
                    Text(self.topic.subtitle).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                Image(systemName: "chevron.forward").font(.footnote).foregroundStyle(.tertiary)
            }
            .padding(12)
            .background(RoundedRectangle(cornerRadius: 16).fill(.card))
        }
    }
}

#[view]
struct CounterCard {
    title: LocalizedStringResource,
    #[state(0)]
    count: i32,
}

impl View for CounterCard {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 12) {
                HStack {
                    Text(self.title).font(.headline)
                    Spacer()
                    Text("{self.count}").font(.title.bold().monospacedDigit())
                }
                HStack(spacing: 10) {
                    Button("Reset", role: .destructive) { self.count = 0 }
                        .disabled(self.count == 0)
                    Spacer()
                    Button("−") { self.count -= 1 }
                    Button("Add") { self.count += 1 }.buttonStyle(.borderedProminent)
                }
                .buttonStyle(.bordered)
                if self.count >= 5 {
                    Text("That is {self.count.get() * 2} when doubled")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .padding(16)
            .background(RoundedRectangle(cornerRadius: 16).fill(.card))
            .animation(.snappy, value: self.count.get())
        }
    }
}

#[view]
struct TopicScreen {
    topic: Topic,
}

impl View for TopicScreen {
    fn body(self) -> impl View {
        ui! {
            VStack {
                match self.topic.title {
                    "Lists" => ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(0..100_000) { |i|
                                HStack {
                                    Text("Row {i + 1}")
                                    Spacer()
                                    Circle().fill(Color::GREEN.opacity(0.2 + (i % 5) as f64 * 0.2)).frame(width: 14, height: 14)
                                }
                                .padding(.horizontal, 20)
                                .frame(height: 52)
                            }
                        }
                    }
                    "State" => VStack(spacing: 16) {
                        CounterCard("First")
                        CounterCard("Second")
                        Spacer()
                    }
                    .padding(16)
                    _ => LayoutDemo()
                }
            }
            .navigationTitle(self.topic.title)
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct LayoutDemo {}

impl View for LayoutDemo {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 20) {
                HStack(alignment: .firstTextBaseline) {
                    Text("Baseline").font(.largeTitle)
                    Text("aligned").font(.caption)
                }
                HStack(spacing: 8) {
                    for color in [Color::RED, Color::ORANGE, Color::YELLOW] {
                        RoundedRectangle(cornerRadius: 10).fill(color).frame(height: 60)
                    }
                }
                ZStack(alignment: .bottomTrailing) {
                    RoundedRectangle(cornerRadius: 16).fill(.teal.opacity(0.25))
                    Text("ZStack").font(.caption).padding(8)
                }
                .frame(height: 100)
                GeometryReader { |g|
                    Text("{g.size.width:.0} × {g.size.height:.0}")
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(Rectangle().stroke(.gray, lineWidth: 1))
                }
            }
            .padding(20)
        }
    }
}

/// Something with colour and detail for the glass to bend.
#[view]
struct Backdrop {}

impl View for Backdrop {
    fn body(self) -> impl View {
        let squares = |light: bool| {
            Path(move |r: Rect| {
                let mut path = BezPath::new();
                let side = 31.0;
                for y in 0..(r.height() / side).ceil() as usize {
                    for x in (0..(r.width() / side).ceil() as usize).filter(|x| (x + y).is_multiple_of(2) == light) {
                        let (x, y) = (r.x0 + x as f64 * side, r.y0 + y as f64 * side);
                        path.move_to((x, y));
                        [(x + side, y), (x + side, y + side), (x, y + side)].into_iter().for_each(|p| path.line_to(p));
                        path.close_path();
                    }
                }
                path
            })
        };
        ui! {
            ZStack {
                LinearGradient([Color::INDIGO, Color::PINK, Color::ORANGE, Color::TEAL], UnitPoint::TOP_LEADING, UnitPoint::BOTTOM_TRAILING)
                    .ignoresSafeArea()
                squares(true).fill(.white.opacity(0.35)).ignoresSafeArea()
                squares(false).fill(.black.opacity(0.15)).ignoresSafeArea()
            }
        }
    }
}

// Controls

#[view]
struct ControlsScreen {
    #[state(true)]
    wifi: bool,
    #[state(0.4)]
    volume: f64,
    #[state(2)]
    guests: i32,
    #[state(1)]
    size: i32,
    #[state]
    name: String,
    #[state]
    password: String,
    #[state(false)]
    sheet: bool,
    #[state(false)]
    alert: bool,
}

impl View for ControlsScreen {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                Form {
                    Section("Input") {
                        TextField("Name", text: $name)
                        SecureField("Password", text: $password)
                        if !self.name.get().is_empty() {
                            Text("Hello, {self.name}!").foregroundStyle(.secondary)
                        }
                    }
                    Section("Values", footer: "Bindings keep every control in step.") {
                        Toggle("Wi-Fi", isOn: $wifi)
                        Stepper("{self.guests} guests", value: $guests, in: 1..=8)
                        HStack(spacing: 12) {
                            Image(systemName: "sun.max").foregroundStyle(.secondary)
                            Slider(value: $volume, in: 0.0..=1.0).accessibilityLabel("Volume")
                            Text("{self.volume.get() * 100.0:.0}%").font(.body.monospacedDigit()).fixedSize().frame(minWidth: 48, alignment: .trailing)
                        }
                        ProgressView(value: self.volume.get())
                        Picker(selection: $size, options: [(0, "Small"), (1, "Medium"), (2, "Large")]).pickerStyle(.segmented)
                    }
                    Section("Presentation") {
                        Button("Show sheet") { self.sheet = true }
                        Button("Delete everything", role: .destructive) { self.alert = true }
                        HStack {
                            Text("Loading")
                            Spacer()
                            ProgressView()
                        }
                    }
                }
                .navigationTitle("Controls")
            }
            .sheet(isPresented: $sheet) { SheetContent() }
            .alert(
                "Delete everything?",
                isPresented: $alert,
                message: "This cannot be undone.",
                buttons: [AlertButton::cancel("Cancel"), AlertButton::destructive("Delete", || {})]
            )
        }
    }
}

#[view]
struct SheetContent {
    #[environment]
    dismiss: Dismiss,
}

impl View for SheetContent {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 16) {
                Image(systemName: "star.fill").font(.system(size: 52)).foregroundStyle(.yellow)
                Text("A sheet").font(.title.bold())
                Text("Drag it down, tap outside, or use the button.")
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                Button("Done") { self.dismiss.call() }.buttonStyle(.borderedProminent)
            }
            .padding(24)
            .presentationDetents(.medium)
        }
    }
}

// Motion

#[view]
struct AnimationScreen {
    #[state(false)]
    expanded: bool,
    #[state(0.25)]
    progress: f64,
    #[state(Vec2::ZERO)]
    drag: Vec2,
}

impl View for AnimationScreen {
    fn body(self) -> impl View {
        let expanded = self.expanded.get();
        let drag = self.drag.get();
        ui! {
            VStack(spacing: 32) {
                RoundedRectangle(cornerRadius: if expanded { 60.0 } else { 20.0 })
                    .fill(if expanded { .pink } else { .blue })
                    .frame(width: if expanded { 220.0 } else { 120.0 }, height: 120)
                    .rotationEffect(if expanded { 8.0 } else { 0.0 })
                Button("Toggle") {
                    withAnimation(.bouncy) { self.expanded.toggle() }
                }
                .buttonStyle(.borderedProminent)

                if expanded {
                    Text("Views fade in and out").transition(.scale)
                }

                ZStack {
                    Circle().stroke(.systemFill, lineWidth: 12)
                    Circle().trim(0.0, self.progress.get()).stroke(.green, lineWidth: 12).rotationEffect(.degrees(-90))
                    Text("{self.progress.get() * 100.0:.0}%").font(.title2.bold())
                }
                .frame(width: 120, height: 120)
                .onTapGesture {
                    let next = if self.progress.get() >= 1.0 { 0.25 } else { self.progress.get() + 0.25 };
                    withAnimation(.spring(response: 0.6, dampingFraction: 0.8)) { self.progress = next }
                }

                Text("Drag me")
                    .font(.headline)
                    .foregroundStyle(.white)
                    .padding(16)
                    .background(Capsule().fill(.orange))
                    .offset(x: drag.x, y: drag.y)
                    .gesture(
                        DragGesture()
                            .onChanged { |v| self.drag = v.translation }
                            .onEnded { |_| withAnimation(.bouncy) { self.drag = Vec2::ZERO } }
                    )
            }
            .navigationTitle("Springs and curves")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Settings

#[view]
struct SettingsScreen {
    #[binding]
    dark: bool,
    #[binding]
    player: bool,
    #[state(false)]
    notifications: bool,
}

impl View for SettingsScreen {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                List {
                    Section {
                        HStack(spacing: 14) {
                            Image(systemName: "person.fill")
                                .font(.system(size: 30))
                                .foregroundStyle(.white)
                                .frame(width: 60, height: 60)
                                .background(Circle().fill(.gray))
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Nguyễn Văn A").font(.title3)
                                Text("Account, cloud and purchases").font(.footnote).foregroundStyle(.secondary)
                            }
                        }
                    }
                    Section("Appearance") {
                        Toggle(isOn: $dark) { SettingLabel("Always dark", "moon.fill", Color::INDIGO) }
                        Toggle(isOn: $player) { SettingLabel("Player above the tab bar", "play.fill", Color::PINK) }
                        Toggle(isOn: $notifications) { SettingLabel("Notifications", "bell.fill", Color::RED) }
                    }
                    Section("More") {
                        NavigationLink(SettingLabel("Accessibility", "person.fill", Color::BLUE)) { access::AccessScreen() }
                        NavigationLink(SettingLabel("Resources", "photo", Color::GREEN)) { resources::ResourcesScreen() }
                        NavigationLink(SettingLabel("Writing", "pencil", Color::INDIGO)) { writing::WritingScreen() }
                        NavigationLink(SettingLabel("Liquid Glass", "sparkles", Color::TEAL)) { GlassTour() }
                        NavigationLink(SettingLabel("Icons", "star.fill", Color::ORANGE)) { IconGallery() }
                        NavigationLink(SettingLabel("Privacy", "lock.fill", Color::BLUE)) {
                            Text("Nothing leaves this device.").navigationTitle("Privacy")
                        }
                    }
                }
                .navigationTitle("Settings")
            }
        }
    }
}

#[view]
struct SettingLabel {
    title: LocalizedStringResource,
    icon: &'static str,
    color: Color,
}

impl View for SettingLabel {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 14) {
                Image(systemName: self.icon)
                    .font(.system(size: 15))
                    .foregroundStyle(.white)
                    .frame(width: 29, height: 29)
                    .background(RoundedRectangle(cornerRadius: 7).fill(self.color))
                Text(self.title)
            }
        }
    }
}

#[view]
struct IconGallery {}

impl View for IconGallery {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                LazyVGrid(columns: [GridItem::Adaptive(150.0)], spacing: 18) {
                    ForEach(ICON_NAMES.to_vec()) { |name|
                        VStack(spacing: 6) {
                            Image(systemName: name).font(.system(size: 26)).foregroundStyle(.blue)
                            Text(name).font(.caption2).lineLimit(1).foregroundStyle(.secondary)
                        }
                    }
                }
                .padding(16)
            }
            .navigationTitle("Icons")
        }
    }
}
