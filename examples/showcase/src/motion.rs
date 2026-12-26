//! Gestures, animation and graphics, with one screen for each group.

use rustui::geometry::KurboShape;
use rustui::prelude::*;

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct MotionTour {}

impl View for MotionTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Fingers") {
                    NavigationLink("Pinch, turn and move") { Pinching() }
                    NavigationLink("One gesture after another") { InTurn() }
                    NavigationLink("A picture up close") { Photos() }
                    NavigationLink("Drag and drop") { Dropping() }
                }
                Section("Animation") {
                    NavigationLink("Springs and curves") { crate::AnimationScreen() }
                    NavigationLink("Phases and keyframes") { Phases() }
                    NavigationLink("Coming and going") { Transitions() }
                    NavigationLink("Numbers and shapes") { Numbers() }
                    NavigationLink("Icons that move") { crate::details::MovingIcons() }
                    NavigationLink("Into sight") { Scrolling() }
                }
                Section("The same thing elsewhere") {
                    NavigationLink("Cards that grow") { Growing() }
                    NavigationLink("Pages out of cards") { Album() }
                    NavigationLink("Glass that changes") { GlassShapes() }
                }
                Section("Graphics") {
                    NavigationLink("Effects") { Effects() }
                    NavigationLink("Materials and masks") { Materials() }
                    NavigationLink("Gradients and lines") { Lines() }
                    NavigationLink("Drawn with code") { Drawn() }
                    NavigationLink("In space") { InSpace() }
                    NavigationLink("Soft and hard edges") { Edges() }
                }
            }
            .navigationTitle("Motion")
        }
    }
}

/// Hills under a sun, as something to look at.
#[view]
struct Landscape {
    hue: f64,
}

impl View for Landscape {
    fn body(self) -> impl View {
        let hills = |height: f64, waves: f64| {
            Path(move |r: Rect| {
                let mut path = BezPath::new();
                path.move_to((r.x0, r.y1));
                for i in 0..=40 {
                    let x = f64::from(i) / 40.0;
                    path.line_to((r.x0 + r.width() * x, r.y1 - r.height() * (height + 0.08 * (x * waves).sin())));
                }
                path.line_to((r.x1, r.y1));
                path.close_path();
                path
            })
        };
        ui! {
            ZStack {
                LinearGradient(colors: [.indigo, .orange, .yellow], startPoint: .top, endPoint: .bottom)
                GeometryReader { |g|
                    Circle().fill(.white.opacity(0.9)).frame(width: g.size.width * 0.2).position(x: g.size.width * 0.7, y: g.size.height * 0.35)
                }
                hills(0.45, 9.0).fill(.purple.opacity(0.6))
                hills(0.32, 6.0).fill(.indigo)
                hills(0.18, 11.0).fill(Color::hex(0x101840))
            }
            .hueRotation(self.hue)
            .clipped()
            .accessibilityElement()
            .accessibilityLabel("Hills under a sun")
        }
    }
}

// Fingers

#[view]
struct Pinching {
    #[state(1.0)]
    zoom: f64,
    #[state(0.0)]
    angle: f64,
    #[state(Vec2::ZERO)]
    place: Vec2,
    /// While fingers are on it. These go back to where they start by themselves.
    #[gesture_state(1.0)]
    pinch: f64,
    #[gesture_state(0.0)]
    turn: f64,
    #[gesture_state(Vec2::ZERO)]
    shift: Vec2,
}

impl View for Pinching {
    fn body(self) -> impl View {
        let place = self.place.get() + self.shift.get();
        ui! {
            VStack {
                Spacer()
                Landscape(0.0)
                    .frame(width: 260, height: 180)
                    .clipShape(RoundedRectangle(cornerRadius: 24))
                    .shadow(color: .black.opacity(0.3), radius: 12, y: 6)
                    .scaleEffect(self.zoom.get() * self.pinch.get())
                    .rotationEffect(self.angle.get() + self.turn.get())
                    .offset(x: place.x, y: place.y)
                    .gesture(
                        DragGesture()
                            .updating($shift) { |value, shift, _| *shift = value.translation }
                            .onEnded { |value| self.place += value.translation }
                            .simultaneously(with: MagnifyGesture()
                                .updating($pinch) { |value, pinch, _| *pinch = value.magnification }
                                .onEnded { |value| self.zoom = (self.zoom.get() * value.magnification).clamp(0.4, 3.0) })
                            .simultaneously(with: RotateGesture()
                                .updating($turn) { |value, turn, _| *turn = value.rotation }
                                .onEnded { |value| self.angle += value.rotation })
                    )
                Spacer()
                Button("Put it back") {
                    withAnimation(.bouncy) { self.zoom = 1.0; self.angle = 0.0; self.place = Vec2::ZERO }
                }
                .buttonStyle(.bordered)
            }
            .frame(maxWidth: .infinity)
            .padding()
            .navigationTitle("Pinch, turn and move")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct InTurn {
    #[state(Vec2::ZERO)]
    place: Vec2,
    #[gesture_state(false, reset: Animation::SNAPPY)]
    held: bool,
    #[gesture_state(Vec2::ZERO, reset: Animation::BOUNCY)]
    pull: Vec2,
    #[state("Nothing yet")]
    said: &'static str,
    #[state(0)]
    taps: i32,
}

impl View for InTurn {
    fn body(self) -> impl View {
        let (held, pull) = (self.held.get(), self.pull.get());
        ui! {
            VStack(spacing: 28) {
                Text("Hold the ball until it grows, then move it.").foregroundStyle(.secondary).multilineTextAlignment(.center)
                Circle()
                    .fill(if held { .orange } else { .blue })
                    .frame(width: 90, height: 90)
                    .scaleEffect(if held { 1.25 } else { 1.0 })
                    .offset(x: pull.x, y: pull.y)
                    .gesture(
                        LongPressGesture(minimumDuration: 0.4)
                            .sequenced(before: DragGesture(minimumDistance: 0))
                            .updating($held) { |value, held, change|
                                *held = matches!(value, SequenceValue::Second(..));
                                change.animation = Some(Animation::SNAPPY);
                            }
                            .updating($pull) { |value, pull, _|
                                if let SequenceValue::Second(_, Some(drag)) = value { *pull = drag.translation }
                            }
                    )
                    .sensoryFeedback(.impact(weight: .medium), trigger: held)
                    .accessibilityLabel("Ball")
                Divider()
                Text("Tap once or twice, or hold").font(.headline)
                    .frame(maxWidth: .infinity)
                    .padding(28)
                    .background(.mint.opacity(0.25), in: .rect(cornerRadius: 20))
                    .gesture(
                        TapGesture(count: 2).onEnded { |_| self.said = "Two taps" }
                            .exclusively(before: TapGesture().onEnded { |_| self.said = "One tap" })
                    )
                    .onLongPressGesture(minimumDuration: 0.6) { self.said = "Held" }
                Text(LocalizedStringResource::from(self.said.get()))
                Divider()
                VStack(spacing: 8) {
                    Text("{self.taps} taps, counted twice")
                    Button("Tap me") { self.taps += 1 }.buttonStyle(.borderedProminent)
                }
                .padding()
                .simultaneousGesture(TapGesture().onEnded { |_| self.taps += 1 })
            }
            .padding()
            .navigationTitle("One gesture after another")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Pages of pictures that can be zoomed. A page turns once its picture is at
/// its edge.
#[view]
struct Photos {
    #[state(0)]
    page: usize,
}

impl View for Photos {
    fn body(self) -> impl View {
        ui! {
            TabView(selection: $page) {
                for i in 0..3 {
                    ZoomView(1.0..=5.0) { Landscape(f64::from(i) * 70.0).aspectRatio(1.5, contentMode: .fit) }
                }
            }
            .tabViewStyle(.page)
            .navigationTitle("A picture up close")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

const FRUIT: [&str; 5] = ["Apple", "Banana", "Cherry", "Mango", "Peach"];

#[view]
struct Dropping {
    #[state(FRUIT.to_vec())]
    left: Vec<&'static str>,
    #[state]
    basket: Vec<&'static str>,
    #[state(false)]
    over: bool,
}

impl View for Dropping {
    fn body(self) -> impl View {
        let (left, basket) = (self.left, self.basket);
        ui! {
            VStack(spacing: 20) {
                Text("Hold a fruit, then carry it to the other side.").foregroundStyle(.secondary)
                HStack(alignment: .top, spacing: 16) {
                    FruitBox("Shop", self.left.get(), false)
                        .dropDestination(for: &'static str) { |fruit, _| {
                            with_animation(Animation::SNAPPY, || {
                                basket.update(|b| b.retain(|f| !fruit.contains(f)));
                                left.update(|l| l.extend(fruit.iter().filter(|f| !l.contains(f)).copied().collect::<Vec<_>>()));
                            });
                            true
                        } }
                    FruitBox("Basket", self.basket.get(), self.over.get())
                        .dropDestination(for: &'static str) { |fruit, _| {
                            with_animation(Animation::SNAPPY, || {
                                left.update(|l| l.retain(|f| !fruit.contains(f)));
                                basket.update(|b| b.extend(fruit.iter().filter(|f| !b.contains(f)).copied().collect::<Vec<_>>()));
                            });
                            true
                        } } isTargeted: { |over| self.over = over }
                }
            }
            .padding()
            .navigationTitle("Drag and drop")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct FruitBox {
    title: LocalizedStringResource,
    fruit: Vec<&'static str>,
    over: bool,
}

impl View for FruitBox {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 10) {
                Text(self.title).font(.headline)
                ForEach(self.fruit) { |f|
                    Text(f).foregroundStyle(.black).padding(.horizontal, 18).padding(.vertical, 12)
                        .background(.yellow, in: .rect(cornerRadius: 12))
                        .draggable(f)
                }
                Spacer()
            }
            .frame(maxWidth: .infinity, minHeight: 330)
            .padding(.vertical, 16)
            .background(if self.over { .green.opacity(0.35) } else { .tertiarySystemFill }, in: .rect(cornerRadius: 20))
        }
    }
}

// Animation

/// What the jumping ball does.
#[derive(Clone)]
struct Pose {
    height: f64,
    stretch: f64,
}
impl Pose {
    const REST: Pose = Pose { height: 0.0, stretch: 1.0 };
}

#[view]
struct Phases {
    #[state(0)]
    likes: i32,
    #[state(0)]
    jumps: i32,
    #[state(false)]
    waving: bool,
}

impl View for Phases {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 36) {
                PhaseAnimator([0.0, 1.0, 2.0]) { |phase|
                    RoundedRectangle(cornerRadius: 16)
                        .fill(if phase == 1.0 { .teal } else { .indigo })
                        .frame(width: 80, height: 80)
                        .rotationEffect(phase * 90.0)
                        .scaleEffect(if phase == 1.0 { 0.7 } else { 1.0 })
                } animation: { |phase| if phase == 0.0 { .smooth(duration: 0.8) } else { .bouncy(duration: 0.8) } }
                .accessibilityHidden(true)

                Button { self.likes += 1 } label: {
                    HStack {
                        Image(systemName: "heart.fill")
                            .foregroundStyle(.red)
                            .phaseAnimator([1.0, 1.6, 0.9], trigger: self.likes.get()) { |heart, size| heart.scaleEffect(size) } animation: { |_| .bouncy(duration: 0.3) }
                        Text("{self.likes} likes")
                    }
                }
                .buttonStyle(.bordered)

                Circle().fill(.orange).frame(width: 70, height: 70)
                    .keyframeAnimator(initialValue: Pose::REST, trigger: self.jumps.get()) { |ball, pose|
                        ball.scaleEffect(x: 2.0 - pose.stretch, y: pose.stretch, anchor: .bottom).offset(x: 0, y: pose.height)
                    } keyframes: { |_|
                        KeyframeTrack(.height) {
                            LinearKeyframe(0.0, duration: 0.15)
                            CubicKeyframe(-90.0, duration: 0.3)
                            CubicKeyframe(0.0, duration: 0.3)
                            SpringKeyframe(0.0, duration: 0.4, spring: .bouncy)
                        }
                        KeyframeTrack(.stretch) {
                            LinearKeyframe(0.7, duration: 0.15)
                            CubicKeyframe(1.2, duration: 0.2)
                            CubicKeyframe(1.0, duration: 0.4)
                            SpringKeyframe(1.0, duration: 0.4, spring: .bouncy)
                        }
                    }
                    .padding(.top, 60)
                    .accessibilityHidden(true)
                Button("Jump") { self.jumps += 1 }.buttonStyle(.borderedProminent)

                HStack(spacing: 24) {
                    Capsule().fill(.pink).frame(width: 60, height: 20)
                        .offset(x: if self.waving.get() { 30.0 } else { 0.0 })
                        .animation(if self.waving.get() { .easeInOut(duration: 0.6).repeatForever() } else { .snappy }, value: self.waving.get())
                    Toggle("Back and forth", isOn: $waving)
                }
                .padding(.horizontal)
            }
            .padding()
            .navigationTitle("Phases and keyframes")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Transitions {
    #[state(true)]
    shown: bool,
    #[state(0)]
    done: i32,
}

impl View for Transitions {
    fn body(self) -> impl View {
        let tile = |name: &'static str, color: Color| {
            ui! { Text(name).foregroundStyle(.white).frame(width: 220, height: 52).background(color, in: .rect(cornerRadius: 14)) }
        };
        ui! {
            VStack(spacing: 14) {
                VStack(spacing: 14) {
                    if self.shown.get() {
                        tile("Fade", Color::hex(0xB3261E)).transition(.opacity)
                        tile("Scale", Color::hex(0x8A4B00)).transition(.scale(scale: 0.3, anchor: .leading).combined(with: .opacity))
                        tile("Slide", Color::hex(0x00695C)).transition(.slide)
                        tile("Push", Color::hex(0x1A4FA0)).transition(.push(from: .leading))
                        tile("Blur", Color::hex(0x5B3FA8)).transition(.blurReplace)
                        tile("In one way, out another", Color::hex(0x8E2470))
                            .transition(.asymmetric(insertion: .move(edge: .bottom).combined(with: .opacity), removal: .scale))
                    }
                }
                .frame(height: 390)
                Button(if self.shown.get() { "Hide" } else { "Show" }) {
                    withAnimation(.smooth(duration: 0.7)) { self.shown.toggle() } completion: { self.done += 1 }
                }
                .buttonStyle(.borderedProminent)
                Text("{self.done} animations are done").foregroundStyle(.secondary)
            }
            .padding()
            .navigationTitle("Coming and going")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// A star whose points can grow.
#[animatable]
struct Star {
    #[animatable_ignored]
    points: usize,
    depth: f64,
}
impl Shape for Star {
    fn path(&self, r: Rect) -> BezPath {
        let mut path = BezPath::new();
        for i in 0..2 * self.points {
            let angle = std::f64::consts::PI * (i as f64 / self.points as f64 - 0.5);
            let radius = r.width().min(r.height()) / 2.0 * if i % 2 == 0 { 1.0 } else { self.depth };
            let p = r.center() + Vec2::from_angle(angle) * radius;
            if i == 0 { path.move_to(p) } else { path.line_to(p) }
        }
        path.close_path();
        path
    }
}

/// A number that counts up on its way.
#[animatable]
#[view]
struct Amount {
    value: f64,
}
impl View for Amount {
    fn body(self) -> impl View {
        ui! { Text("{self.value:.0} points").font(.title2.monospacedDigit()) }
    }
}

#[view]
struct Numbers {
    #[state(109)]
    count: i32,
    #[state(false)]
    pointed: bool,
}

impl View for Numbers {
    fn body(self) -> impl View {
        let count = self.count.get();
        ui! {
            VStack(spacing: 28) {
                Text("{count}").font(.system(size: 72, weight: .bold)).contentTransition(.numericText(value: count))
                Amount(f64::from(count) * 10.0)
                HStack(spacing: 14) {
                    Button("−") { withAnimation { self.count -= 7 } }.accessibilityLabel("Less")
                    Button("+") { withAnimation { self.count += 13 } }.accessibilityLabel("More points")
                }
                .buttonStyle(.bordered)
                Divider()
                Star(7, if self.pointed.get() { 0.35 } else { 0.85 })
                    .fill(.orange)
                    .frame(width: 180, height: 180)
                Button("Change the star") { withAnimation(.bouncy) { self.pointed.toggle() } }.buttonStyle(.borderedProminent)
            }
            .padding()
            .navigationTitle("Numbers and shapes")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Scrolling {}

impl View for Scrolling {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                VStack(spacing: 18) {
                    for i in 0..14 {
                        Landscape(f64::from(i) * 25.0)
                            .frame(height: 150)
                            .clipShape(RoundedRectangle(cornerRadius: 24))
                            .scrollTransition { |effect, phase|
                                effect.opacity(if phase.is_identity() { 1.0 } else { 0.2 })
                                    .scaleEffect(if phase.is_identity() { 1.0 } else { 0.8 })
                                    .blur(if phase.is_identity() { 0.0 } else { 6.0 })
                            }
                    }
                }
                .padding(.horizontal, 24)
            }
            .navigationTitle("Into sight")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// The same thing elsewhere

const PARTS_OF_DAY: [&str; 3] = ["Morning", "Noon", "Evening"];

#[view]
struct Growing {
    #[namespace]
    space: Namespace,
    #[state(0)]
    chosen: usize,
    #[state(None)]
    open: Option<usize>,
}

impl View for Growing {
    fn body(self) -> impl View {
        let hue = |i: usize| i as f64 * 60.0;
        ui! {
            VStack(spacing: 24) {
                // A line that follows the chosen title.
                HStack(spacing: 24) {
                    for (i, name) in PARTS_OF_DAY.into_iter().enumerate() {
                        Button { withAnimation(.snappy) { self.chosen = i } } label: {
                            Text(name).font(.headline).foregroundStyle(.primary).padding(.vertical, 12).matchedGeometryEffect(id: i, in: self.space)
                        }
                        .accessibilityAddTraits(if i == self.chosen.get() { AccessibilityTraits::IS_SELECTED } else { AccessibilityTraits::default() })
                    }
                }
                .overlay(alignment: .bottom) {
                    Capsule().fill(.blue).frame(height: 3)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                        .matchedGeometryEffect(id: self.chosen.get(), in: self.space, isSource: false)
                }
                ZStack {
                    if let Some(i) = self.open.get() {
                        Landscape(hue(i))
                            .clipShape(RoundedRectangle(cornerRadius: 36))
                            .matchedGeometryEffect(id: ("card", i), in: self.space)
                            .frame(height: 420)
                            .onTapGesture { withAnimation(.spring(duration: 0.5, bounce: 0.2)) { self.open = None } }
                    } else {
                        HStack(spacing: 14) {
                            for i in 0..3 {
                                Landscape(hue(i))
                                    .clipShape(RoundedRectangle(cornerRadius: 16))
                                    .matchedGeometryEffect(id: ("card", i), in: self.space)
                                    .frame(height: 110)
                                    .onTapGesture { withAnimation(.spring(duration: 0.5, bounce: 0.2)) { self.open = Some(i) } }
                            }
                        }
                    }
                }
                .frame(height: 440)
                Text("Tap a card").foregroundStyle(.secondary)
            }
            .padding()
            .navigationTitle("Cards that grow")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Album {
    #[namespace]
    space: Namespace,
}

impl View for Album {
    fn body(self) -> impl View {
        let space = self.space;
        ui! {
            ScrollView {
                LazyVGrid(columns: [GridItem::Flexible, GridItem::Flexible], spacing: 16) {
                    ForEach(0..12usize) { |i|
                        NavigationLink {
                            Picture(i).navigationTransition(.zoom(sourceID: i, in: space))
                        } label: {
                            Landscape(i as f64 * 30.0)
                                .frame(height: 150)
                                .clipShape(RoundedRectangle(cornerRadius: 20))
                                .matchedTransitionSource(id: i, in: space)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(16)
            }
            .navigationTitle("Pages out of cards")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Add", systemImage: "plus") {} }
        }
    }
}

#[view]
struct Picture {
    number: usize,
}

impl View for Picture {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Landscape(self.number as f64 * 30.0).frame(height: 420)
                    Text("Picture {self.number + 1}").font(.title.bold()).padding(.horizontal)
                    Text("Pull it down, or swipe it to the right, and it goes back into its card.").foregroundStyle(.secondary).padding(.horizontal)
                }
            }
        }
    }
}

#[view]
struct GlassShapes {
    #[namespace]
    space: Namespace,
    #[state(false)]
    open: bool,
}

impl View for GlassShapes {
    fn body(self) -> impl View {
        ui! {
            ZStack {
                Landscape(0.0).ignoresSafeArea()
                VStack {
                    Spacer()
                    GlassEffectContainer(spacing: 24) {
                        if self.open.get() {
                            VStack(spacing: 18) {
                                for name in ["Share", "Copy", "Move"] { Text(name).font(.headline).frame(maxWidth: .infinity) }
                            }
                            .frame(width: 220)
                            .padding(24)
                            .glassEffect(.regular, in: .rect(cornerRadius: 34))
                            .glassEffectID("menu", in: self.space)
                            .onTapGesture { withAnimation(.bouncy) { self.open = false } }
                        } else {
                            Image(systemName: "ellipsis").font(.title2).frame(width: 64, height: 64)
                                .glassEffect(.regular.interactive())
                                .glassEffectID("menu", in: self.space)
                                .onTapGesture { withAnimation(.bouncy) { self.open = true } }
                                .accessibilityLabel("Menu")
                        }
                    }
                    .padding(.bottom, 60)
                }
            }
            .navigationTitle("Glass that changes")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Graphics

#[view]
struct Effects {
    #[state(0.0)]
    blur: f64,
    #[state(0.0)]
    brightness: f64,
    #[state(1.0)]
    contrast: f64,
    #[state(1.0)]
    saturation: f64,
    #[state(0.0)]
    hue: f64,
    #[state(false)]
    inverted: bool,
}

impl View for Effects {
    fn body(self) -> impl View {
        let picture = ui! {
            Landscape(0.0)
                .blur(radius: self.blur.get())
                .brightness(self.brightness.get())
                .contrast(self.contrast.get())
                .saturation(self.saturation.get())
                .hueRotation(.degrees(self.hue.get()))
        };
        ui! {
            VStack(spacing: 0) {
                ZStack { if self.inverted.get() { { picture.color_invert() } } else { { picture } } }
                    .frame(height: 230)
                    .clipShape(RoundedRectangle(cornerRadius: 24))
                    .padding()
                List {
                    EffectSlider("Blur", $blur, 0.0..=20.0)
                    EffectSlider("Brightness", $brightness, -0.5..=0.5)
                    EffectSlider("Contrast", $contrast, 0.0..=2.0)
                    EffectSlider("Saturation", $saturation, 0.0..=2.0)
                    EffectSlider("Hue", $hue, 0.0..=360.0)
                    Toggle("Inverted", isOn: $inverted)
                }
            }
            .background(.systemGroupedBackground)
            .navigationTitle("Effects")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct EffectSlider {
    name: LocalizedStringResource,
    #[binding]
    value: f64,
    range: std::ops::RangeInclusive<f64>,
}

impl View for EffectSlider {
    fn body(self) -> impl View {
        ui! {
            HStack {
                Text(self.name.clone()).frame(width: 110, alignment: .leading)
                Slider(value: $value, in: self.range.clone()).accessibilityLabel(self.name)
            }
        }
    }
}

#[view]
struct Materials {
    #[state(4)]
    mode: usize,
}

impl View for Materials {
    fn body(self) -> impl View {
        const MATERIALS: [(&str, Material); 5] = [
            ("Ultra thin", Material::ULTRA_THIN_MATERIAL),
            ("Thin", Material::THIN_MATERIAL),
            ("Regular", Material::REGULAR_MATERIAL),
            ("Thick", Material::THICK_MATERIAL),
            ("Ultra thick", Material::ULTRA_THICK_MATERIAL),
        ];
        const MODES: [BlendMode; 6] =
            [BlendMode::Normal, BlendMode::Multiply, BlendMode::Screen, BlendMode::Overlay, BlendMode::Difference, BlendMode::PlusLighter];
        ui! {
            ScrollView {
                VStack(spacing: 24) {
                    ZStack {
                        Landscape(0.0)
                        VStack(spacing: 10) {
                            for (name, material) in MATERIALS {
                                Text(name).font(.headline).frame(width: 200, height: 48).background(material, in: .rect(cornerRadius: 14))
                            }
                        }
                    }
                    .frame(height: 340)
                    .clipShape(RoundedRectangle(cornerRadius: 24))

                    LinearGradient(colors: [.pink, .orange, .blue], startPoint: .leading, endPoint: .trailing)
                        .frame(height: 80)
                        .mask { Text("Masked").font(.system(size: 64, weight: .black)) }
                        .accessibilityHidden(true)

                    ZStack {
                        Circle().fill(.red).frame(width: 130).offset(x: -45, y: 0)
                        Circle().fill(.green).frame(width: 130).offset(x: 45, y: 0).blendMode(MODES[self.mode.get()])
                    }
                    .frame(maxWidth: .infinity, height: 150)
                    .compositingGroup()
                    .accessibilityHidden(true)
                    Picker("Blend mode", selection: $mode) {
                        Text("Normal").tag(0usize)
                        Text("Multiply").tag(1usize)
                        Text("Screen").tag(2usize)
                        Text("Overlay").tag(3usize)
                        Text("Difference").tag(4usize)
                        Text("Plus lighter").tag(5usize)
                    }
                }
                .padding()
            }
            .navigationTitle("Materials and masks")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Lines {
    #[state(false)]
    marching: bool,
}

impl View for Lines {
    fn body(self) -> impl View {
        let rainbow = [Color::RED, Color::YELLOW, Color::GREEN, Color::BLUE, Color::PURPLE, Color::RED];
        ui! {
            ScrollView {
                VStack(spacing: 30) {
                    HStack(spacing: 18) {
                        Circle().fill(RadialGradient(colors: [.white, .teal, .indigo], center: .topLeading, startRadius: 0, endRadius: 130)).frame(width: 100, height: 100)
                        Circle().fill(AngularGradient(colors: rainbow, center: .center)).frame(width: 100, height: 100)
                        Circle().trim(from: 0.0, to: 0.75)
                            .stroke(AngularGradient(colors: rainbow, center: .center), style: StrokeStyle(lineWidth: 16, lineCap: .round))
                            .frame(width: 84, height: 84)
                    }
                    RoundedRectangle(cornerRadius: 26)
                        .strokeBorder(.blue, style: StrokeStyle(lineWidth: 4, lineCap: .round, dash: [10, 10], dashPhase: if self.marching.get() { 20.0 } else { 0.0 }))
                        .frame(height: 100)
                        .animation(.linear(duration: 0.8).repeatForever(autoreverses: false), value: self.marching.get())
                        .onAppear { self.marching = true }
                    HStack(spacing: 18) {
                        UnevenRoundedRectangle(topLeadingRadius: 34, bottomTrailingRadius: 34).fill(.pink).frame(height: 80)
                        Star(5, 0.45).fill(.yellow).frame(width: 90, height: 90).shadow(color: .black.opacity(0.5), radius: 6, y: 5)
                        Star(5, 0.45).stroke(.orange, style: StrokeStyle(lineWidth: 6, lineJoin: .round)).frame(width: 80, height: 80)
                    }
                    Text("Gradients on text").font(.largeTitle.bold())
                        .foregroundStyle(.linearGradient(colors: [.pink, .orange, .yellow], startPoint: .leading, endPoint: .trailing))
                    HStack(spacing: 18) {
                        ForEach([Color::BLUE, Color::GREEN, Color::ORANGE, Color::GRAY], id: |c| format!("{c:?}")) { |c|
                            RoundedRectangle(cornerRadius: 14).fill(c.gradient()).frame(height: 60)
                        }
                    }
                    Text("Shadows have the shape of the view").font(.title3.bold()).foregroundStyle(.purple).shadow(color: .purple.opacity(0.6), radius: 3, y: 3)
                }
                .padding()
            }
            .navigationTitle("Gradients and lines")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Drawn {}

impl View for Drawn {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 30) {
                TimelineView(.animation) { |timeline|
                    let time = timeline.time;
                    Canvas { |context, size|
                        let r = size.width.min(size.height) / 2.0;
                        context.translate_by(size.width / 2.0, size.height / 2.0);
                        for i in 0..36 {
                            let angle = f64::from(i) * 10.0 + time * 20.0;
                            let wave = (time * 2.0 + f64::from(i) * 0.5).sin();
                            context.opacity = 0.35 + 0.65 * (0.5 + wave / 2.0);
                            let at = Point::ZERO + Vec2::from_angle(angle.to_radians()) * (r * (0.7 + 0.2 * wave));
                            context.fill(rustui::kurbo::Circle::new(at, 7.0).to_path(0.05), if i % 2 == 0 { Color::BLUE } else { Color::PINK });
                        }
                        context.opacity = 1.0;
                        context.stroke(rustui::kurbo::Circle::new(Point::ZERO, r * 0.35).to_path(0.05), Color::GRAY, StrokeStyle().line_width(2).dash([4, 6]));
                        context.draw(Text("Canvas").font(Font::HEADLINE), Point::ZERO);
                    }
                }
                .frame(height: 300)
                .accessibilityElement()
                .accessibilityLabel("Dots that go round in circles")
                TimelineView(.periodic(by: 1.0)) { |timeline|
                    // Tests want the same time in every run.
                    let date = if crate::data::STEADY.load(std::sync::atomic::Ordering::Relaxed) { Date(2026, 7, 14) } else { timeline.date };
                    Text(date, format: .dateTime(date: .omitted, time: .standard)).font(.system(size: 40, weight: .light))
                }
            }
            .padding()
            .navigationTitle("Drawn with code")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct InSpace {
    #[state(false)]
    turned: bool,
    #[state(30.0)]
    angle: f64,
}

impl View for InSpace {
    fn body(self) -> impl View {
        let turned = self.turned.get();
        ui! {
            VStack(spacing: 34) {
                ZStack {
                    Landscape(0.0).frame(width: 240, height: 150).clipShape(RoundedRectangle(cornerRadius: 20))
                        .opacity(if turned { 0.0 } else { 1.0 })
                    Text("The other side").font(.headline).foregroundStyle(.white)
                        .frame(width: 240, height: 150)
                        .background(Color::hex(0x5B3FA8), in: .rect(cornerRadius: 20))
                        .rotation3DEffect(.degrees(180), axis: (x: 0, y: 1, z: 0))
                        .opacity(if turned { 1.0 } else { 0.0 })
                }
                .rotation3DEffect(.degrees(if turned { 180.0 } else { 0.0 }), axis: (x: 0, y: 1, z: 0), perspective: 0.5)
                Button("Turn over") { withAnimation(.spring(duration: 0.7, bounce: 0.2)) { self.turned.toggle() } }.buttonStyle(.borderedProminent)
                Landscape(120.0).frame(width: 220, height: 140)
                    .rotation3DEffect(.degrees(self.angle.get()), axis: (x: 1, y: 0, z: 0), anchor: .bottom)
                Slider(value: $angle, in: -80.0..=80.0).accessibilityLabel("Angle")
            }
            .padding()
            .navigationTitle("In space")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Edges {
    #[state(false)]
    hard: bool,
}

impl View for Edges {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                VStack(spacing: 12) {
                    for i in 0..16 { Landscape(f64::from(i) * 22.0).frame(height: 90).clipShape(RoundedRectangle(cornerRadius: 18)) }
                }
                .padding(.horizontal)
            }
            .scrollEdgeEffectStyle(if self.hard.get() { ScrollEdgeEffectStyle::Hard } else { ScrollEdgeEffectStyle::Soft }, for: .all)
            .navigationTitle("Soft and hard edges")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .bottomBar) { Button(if self.hard.get() { "Hard" } else { "Soft" }) { self.hard.toggle() } } }
        }
    }
}
