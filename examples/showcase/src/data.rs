//! State, shared models, background work and long lists. Every card counts how
//! often its `body` has run, which should be no more than what you change.

use rustui::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// Leaves out what is different every time, for tests that compare two runs:
/// the counts, and work on other threads.
pub static STEADY: AtomicBool = AtomicBool::new(false);

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct DataTour {}

impl View for DataTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("State") {
                    NavigationLink("What runs again") { UpdatesScreen() }
                    NavigationLink("A shared model") { CartScreen() }
                    NavigationLink("Up and down the tree") { TreeScreen() }
                }
                Section("Time") {
                    if !STEADY.load(Relaxed) { NavigationLink("Background work") { TaskScreen() } }
                    NavigationLink("Following a finger") { EffectScreen() }
                }
                Section("Long content") {
                    NavigationLink("Rows of any height") { FeedScreen() }
                    NavigationLink("Lazy grids and stacks") { GridScreen() }
                }
            }
            .navigationTitle("Data")
        }
    }
}

/// Counts how often the body it is in has run.
type Runs = Rc<Cell<u32>>;
fn count(runs: &Runs) -> u32 {
    runs.set(runs.get() + 1);
    if STEADY.load(Relaxed) { 0 } else { runs.get() }
}

/// A title, the number of runs, and something to look at or touch.
#[view]
struct Card<C: View> {
    title: LocalizedStringResource,
    runs: u32,
    content: C,
}
impl<C: View> View for Card<C> {
    fn body(self) -> impl View {
        ui! {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text(self.title).font(.headline)
                    Spacer()
                    Text("body: {self.runs}").font(.footnote.monospacedDigit()).foregroundStyle(.secondary)
                }
                self.content
            }
            .padding(16)
            .background(RoundedRectangle(cornerRadius: 16).fill(.secondarySystemBackground))
        }
    }
}

// What runs again

#[view]
struct UpdatesScreen {
    #[state(0)]
    count: i32,
    #[state(false)]
    even: bool,
    #[state_object]
    runs: Runs,
}
impl View for UpdatesScreen {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            ScrollView {
                VStack(spacing: 14) {
                    Card("The screen", runs) { Text("It passes its state on without reading it, so it runs once.").font(.subheadline) }
                    Shows("Reads the count", $count)
                    Changes($count)
                    Parity("Gets a value that changes less often", $count)
                    OwnState("Has a state of its own")
                }
                .padding(16)
            }
            .navigationTitle("What runs again")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#[view]
struct Shows {
    title: LocalizedStringResource,
    #[binding]
    count: i32,
    #[state_object]
    runs: Runs,
}
impl View for Shows {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! { Card(self.title, runs) { Text(self.count.get().to_string()).font(.title.bold().monospacedDigit()) } }
    }
}
#[view]
struct Changes {
    #[binding]
    count: i32,
    #[state_object]
    runs: Runs,
}
impl View for Changes {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            Card("Only writes it", runs) {
                HStack {
                    Button("Add one") { self.count += 1 }.buttonStyle(.borderedProminent)
                    Button("Add ten, slowly") { withAnimation(.easeInOut(duration: 1.0)) { self.count += 10 } }.buttonStyle(.bordered)
                }
            }
        }
    }
}
#[view]
struct Parity {
    title: LocalizedStringResource,
    #[binding]
    count: i32,
    #[state_object]
    runs: Runs,
}
impl View for Parity {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! { Card(self.title, runs) { Fives(self.count.get() / 5) } }
    }
}
#[view]
struct Fives {
    fives: i32,
    #[state_object]
    runs: Runs,
}
impl View for Fives {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! { Card("Skipped while the number of fives is the same", runs) { Text(self.fives.to_string()).font(.title3) } }
    }
}
#[view]
struct OwnState {
    title: LocalizedStringResource,
    #[state(40.0)]
    width: f64,
    #[state_object]
    runs: Runs,
}
impl View for OwnState {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            Card(self.title, runs) {
                Slider(value: $width, in: 20.0..=250.0).accessibilityLabel("Width")
                Capsule().fill(.orange).frame(width: self.width.get(), height: 12)
            }
        }
    }
}

// A shared model

#[observable]
#[derive(Default)]
pub struct Cart {
    /// Numbers that tell the items apart, and their icons.
    items: Vec<(usize, &'static str)>,
    coupon: String,
}
impl Cart {
    fn add(&self) {
        const ICONS: [&str; 5] = ["star.fill", "heart.fill", "bell.fill", "bolt.fill", "moon.fill"];
        self.items.update(|i| {
            let n = i.last().map_or(0, |i| i.0 + 1);
            i.push((n, ICONS[n % ICONS.len()]));
        });
    }
}

#[view]
struct CartScreen {
    /// Made when the screen appears, and kept while it is there.
    #[state_object]
    cart: Cart,
    #[state_object]
    runs: Runs,
}
impl View for CartScreen {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        let cart = (*self.cart).clone();
        ui! {
            ScrollView {
                VStack(spacing: 14) {
                    Card("The screen", runs) { Text("The cards share one model. Each runs again only for the fields it reads.").font(.subheadline) }
                    CartItems(cart.clone())
                    CartCoupon(cart.clone())
                    CartTotal()
                }
                .padding(16)
                .environment(cart)
            }
            .navigationTitle("A shared model")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#[view]
struct CartItems {
    cart: Cart,
    #[state_object]
    runs: Runs,
}
impl View for CartItems {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            Card("Reads the items", runs) {
                HStack(spacing: 4) {
                    ForEach(self.cart.items.get(), id: |i| i.0) { |item| Image(systemName: item.1).font(.title2).foregroundStyle(.orange).transition(.scale) }
                }
                .frame(height: 40)
                HStack {
                    Button("Add") { withAnimation(.bouncy) { self.cart.add() } }
                    Button("Remove") { withAnimation(.snappy) { self.cart.items.update(|i| i.pop()) } }
                }
                .buttonStyle(.bordered)
            }
        }
    }
}
#[view]
struct CartCoupon {
    cart: Cart,
    #[state_object]
    runs: Runs,
}
impl View for CartCoupon {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! { Card("Edits the coupon", runs) { TextField("Coupon", text: $cart.coupon).textFieldStyle(.roundedBorder) } }
    }
}
#[view]
struct CartTotal {
    #[environment]
    cart: Cart,
    #[state_object]
    runs: Runs,
}
impl View for CartTotal {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        let price = self.cart.items.with(Vec::len) as f64 * if self.cart.coupon == "HALF" { 0.5 } else { 1.0 };
        ui! {
            Card("Reads both, from the environment", runs) {
                Text("{price:.2} €").font(.title2.bold().monospacedDigit())
                Text("The coupon HALF takes off 50%.").font(.footnote).foregroundStyle(.secondary)
            }
        }
    }
}

// Environment keys and preferences

/// How much room controls take. Every view has one, whether it is set or not.
struct Density;
impl EnvironmentKey for Density {
    type Value = f64;
    fn default_value() -> f64 {
        1.0
    }
}
/// The width of the widest label, so that all can have it.
struct Widest;
impl PreferenceKey for Widest {
    type Value = f64;
    fn default_value() -> f64 {
        0.0
    }
    fn reduce(value: &mut f64, next: f64) {
        *value = value.max(next);
    }
}

#[view]
struct TreeScreen {
    #[state(1.0)]
    density: f64,
    #[state(0.0)]
    widest: f64,
    #[state(false)]
    aligned: bool,
}
impl View for TreeScreen {
    fn body(self) -> impl View {
        let width = self.aligned.get().then(|| self.widest.get());
        ui! {
            Form {
                Section("Down: an environment key", footer: "The second bar has no value of its own, and uses the default.") {
                    Slider(value: $density, in: 0.3..=2.0).accessibilityLabel("Density")
                    VStack(alignment: .leading) {
                        DensityBar().environment(Density, self.density.get())
                        DensityBar()
                    }
                }
                Section("Up: a preference", footer: "Labels report their width, and the widest one decides.") {
                    Toggle("Align", isOn: $aligned.animation(.snappy))
                    VStack(alignment: .leading) {
                        for name in ["Name", "Street and number", "City"] {
                            HStack {
                                Measured(name, width)
                                RoundedRectangle(cornerRadius: 6).fill(.tertiarySystemFill).frame(height: 28)
                            }
                        }
                    }
                    .onPreferenceChange(Widest) { |w| self.widest = w }
                }
            }
            .navigationTitle("Up and down the tree")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#[view]
struct DensityBar {
    #[environment(Density)]
    density: f64,
}
impl View for DensityBar {
    fn body(self) -> impl View {
        Capsule().fill(Color::TEAL).frame(Frame::new().width(120.0 * *self.density).height(16))
    }
}
#[view]
struct Measured {
    name: LocalizedStringResource,
    width: Option<f64>,
    #[state(0.0)]
    own: f64,
}
impl View for Measured {
    fn body(self) -> impl View {
        let own = self.own;
        let mut frame = Frame::new().alignment(Alignment::LEADING);
        if let Some(w) = self.width {
            frame = frame.width(w);
        }
        Text(self.name).fixed_size().on_geometry_change(|g| g.size.width, move |w| own.set(w)).frame(frame).preference(Widest, own.get())
    }
}

// Tasks

#[view]
struct TaskScreen {
    #[state(0)]
    seconds: i32,
    #[state]
    query: String,
    #[state]
    found: Option<Vec<&'static str>>,
    #[state]
    sum: Option<u64>,
}
impl View for TaskScreen {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("While this screen is open") {
                    Text("Open for {self.seconds} s").monospacedDigits().task {
                        loop {
                            sleep(Duration::from_secs(1)).await;
                            self.seconds += 1;
                        }
                    }
                }
                Section("Search as you type", footer: "Starts when typing pauses, and forgets searches that are out of date.") {
                    TextField("Icon", text: $query)
                    Matches(self.found.get())
                }
                .task(id: self.query.get()) {
                    self.found = None::<Vec<&'static str>>;
                    sleep(Duration::from_millis(400)).await;
                    let query = self.query.get().to_lowercase();
                    let found = detached(move || ICON_NAMES.iter().copied().filter(|n| n.contains(&query)).take(4).collect::<Vec<_>>()).await;
                    self.found = Some(found);
                }
                Section("On another thread") {
                    HStack {
                        Text("Adding up numbers")
                        Spacer()
                        match self.sum.get() {
                            Some(sum) => Text(sum.to_string()).foregroundStyle(.secondary)
                            None => ProgressView()
                        }
                    }
                    .task {
                        self.sum = Some(detached(|| {
                            std::thread::sleep(Duration::from_millis(1500));
                            (0..=1_000_000_u64).sum::<u64>()
                        }).await);
                    }
                }
            }
            .navigationTitle("Background work")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
trait MonospacedDigits: View {
    fn monospaced_digits(self) -> impl View {
        self.font(Font::BODY.monospaced_digit())
    }
}
impl<V: View> MonospacedDigits for V {}
#[view]
struct Matches {
    names: Option<Vec<&'static str>>,
}
impl View for Matches {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 18) {
                match self.names.clone() {
                    None => ProgressView()
                    Some(names) => HStack(spacing: 18) {
                        if names.is_empty() { Text("Nothing found").foregroundStyle(.secondary) }
                        ForEach(names) { |n| Image(systemName: n).font(.title2).foregroundStyle(.blue) }
                    }
                }
            }
            .frame(height: 30)
        }
    }
}

// Effects

#[view]
struct EffectScreen {
    #[state(Vec2::ZERO)]
    pull: Vec2,
    #[state_object]
    runs: Runs,
}
impl View for EffectScreen {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            ScrollView {
                VStack(spacing: 14) {
                    Card("The screen", runs) {
                        Text("Drag the ball, or scroll. Effects follow without running any body.").font(.subheadline)
                    }
                    Circle().fill(LinearGradient([Color::YELLOW, Color::ORANGE], UnitPoint::TOP, UnitPoint::BOTTOM))
                        .frame(width: 90, height: 90)
                        .visualEffect { |ball, _|
                            ball.scaleEffect(1.0 + self.pull.get().hypot() / 400.0).offset(x: self.pull.get().x, y: self.pull.get().y)
                        }
                        .gesture(
                            DragGesture()
                                .onChanged { |v| self.pull = v.translation }
                                .onEnded { |_| self.pull = Vec2::ZERO }
                        )
                        .frame(height: 160)
                    for row in 0..14 {
                        RoundedRectangle(cornerRadius: 16)
                            .fill(if row % 2 == 0 { .indigo } else { .teal })
                            .frame(height: 70)
                            .visualEffect { |card, g|
                                let away = ((g.frame.center().y - 437.0) / 437.0).clamp(-1.0, 1.0);
                                card.scaleEffect(1.0 - away.abs() * 0.25).opacity(1.0 - away.abs() * 0.6).rotationEffect(away * 6.0)
                            }
                    }
                }
                .padding(16)
            }
            .navigationTitle("Following a finger")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Long content

#[derive(Clone, PartialEq)]
struct Post {
    id: usize,
    words: usize,
}
impl Identifiable for Post {
    type Id = usize;
    fn id(&self) -> usize {
        self.id
    }
}
impl Post {
    fn new(id: usize) -> Self {
        Post { id, words: 3 + id * 7919 % 40 }
    }
    fn text(&self) -> String {
        const WORDS: [&str; 12] = ["the", "crab", "walks", "sideways", "over", "warm", "stones", "and", "never", "hurries", "at", "low tide"];
        (0..self.words).map(|i| WORDS[(self.id * 31 + i * 17) % WORDS.len()]).collect::<Vec<_>>().join(" ")
    }
}

#[view]
struct FeedScreen {
    #[state((0..10_000).map(Post::new).collect())]
    posts: Vec<Post>,
    #[state(10_000)]
    next: usize,
}
impl View for FeedScreen {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("10 000 posts, as tall as their text") {
                    ForEach(self.posts.get()) { |post| PostRow(post) }
                }
            }
            .navigationTitle("Feed")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                Button("Add", systemImage: "plus") {
                    withAnimation(.snappy) { self.posts.update(|p| p.insert(0, Post::new(self.next.get()))) };
                    self.next += 1;
                }
                Button("Remove", systemImage: "trash") {
                    withAnimation(.snappy) { self.posts.update(|p| if !p.is_empty() { p.remove(0); }) }
                }
            }
        }
    }
}
#[view]
struct PostRow {
    post: Post,
    /// Stays when the row scrolls out of sight and back.
    #[state(0)]
    likes: i32,
    #[state_object]
    runs: Runs,
}
impl View for PostRow {
    fn body(self) -> impl View {
        let runs = count(&self.runs);
        ui! {
            VStack(alignment: .leading, spacing: 8) {
                Text(self.post.text())
                HStack {
                    Button { self.likes += 1 } label: {
                        HStack(spacing: 6) {
                            Image(systemName: if self.likes > 0 { "heart.fill" } else { "heart" })
                            Text(self.likes.get().to_string())
                        }
                    }
                    .tint(.pink)
                    Spacer()
                    Text("body: {runs}").foregroundStyle(.tertiary)
                }
                .font(.footnote)
            }
        }
    }
}

#[view]
struct GridScreen {}
impl View for GridScreen {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Text("LazyHStack").font(.headline).padding(.horizontal, 16)
                    ScrollView(.horizontal, showsIndicators: false) {
                        LazyHStack(spacing: 10) {
                            ForEach(0..5000) { |i|
                                Swatch(i).frame(width: 60.0 + (i * 37 % 90) as f64, height: 80)
                            }
                        }
                        .padding(.horizontal, 16)
                    }
                    Text("LazyVGrid").font(.headline).padding(.horizontal, 16)
                    LazyVGrid(columns: [GridItem::Adaptive(76.0)], spacing: 10) {
                        ForEach(0..20_000) { |i| Swatch(i).frame(height: 60.0 + (i / 4 * 13 % 40) as f64) }
                    }
                    .padding(.horizontal, 16)
                }
                .padding(.vertical, 16)
            }
            .navigationTitle("Lazy grids and stacks")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
#[view]
struct Swatch {
    number: usize,
}
impl View for Swatch {
    fn body(self) -> impl View {
        const COLORS: [Color; 6] = [Color::BLUE, Color::TEAL, Color::GREEN, Color::ORANGE, Color::PINK, Color::PURPLE];
        ui! {
            RoundedRectangle(cornerRadius: 12)
                .fill(COLORS[self.number % COLORS.len()].opacity(0.8))
                .overlay(Text(self.number.to_string()).font(.footnote.bold().monospacedDigit()).foregroundStyle(.white))
        }
    }
}
