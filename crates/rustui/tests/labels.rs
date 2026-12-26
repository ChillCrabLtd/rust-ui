//! Every view and modifier with every label that `ui!` knows of, so that no
//! label is known but does not work. The last test looks whether one is missing.
//!
//! The first two are also the largest views here. If this file takes long to
//! compile, a modifier repeats the type of its view: see `EnvModified`.

#![allow(clippy::unit_arg)]
use rustui::TestApp;
use rustui::prelude::*;
use rustui::views::CubicKeyframe;

#[derive(Clone, PartialEq)]
struct Item {
    name: &'static str,
    children: Option<Vec<Item>>,
}
impl Identifiable for Item {
    type Id = &'static str;
    fn id(&self) -> &'static str {
        self.name
    }
}

#[view]
struct Views {
    #[state(1)]
    n: i32,
    #[state(0.5)]
    x: f64,
    #[state(false)]
    on: bool,
    #[state]
    text: String,
    #[state(Color::RED)]
    color: Color,
    #[state(Date(2026, 1, 2))]
    date: Date,
    #[state(None)]
    one: Option<i32>,
    #[state(None)]
    photo: Option<PhotosPickerItem>,
    #[state(Vec::new())]
    photos: Vec<PhotosPickerItem>,
    #[state(NavigationPath::default())]
    path: NavigationPath,
    #[state(NavigationSplitViewVisibility::All)]
    columns: NavigationSplitViewVisibility,
    #[state(NavigationSplitViewColumn::Sidebar)]
    column: NavigationSplitViewColumn,
}
impl View for Views {
    fn body(self) -> impl View {
        let items = vec![Item { name: "a", children: Some(vec![Item { name: "b", children: None }]) }];
        let request = UrlRequest("https://example.com");
        ui! {
            ScrollView(.vertical, showsIndicators: false) {
                Group {
                    AngularGradient(colors: [.red, .blue], center: .center, startAngle: .degrees(0), endAngle: .degrees(90)).frame(height: 10)
                    AngularGradient(colors: [.red, .blue], center: .center, angle: .degrees(90)).frame(height: 10)
                    AnyLayout(HStackLayout()) { Text("a") }
                    AnyView(Text("a"))
                    AsyncImage(url: "file:///none", scale: 2, transaction: .default)
                    AsyncImage(request: request)
                    Button("a", systemImage: "plus", role: .destructive) {}
                    Button("a", action: { self.on.toggle() })
                    Canvas { |cx, size| cx.fill(Rect::from_origin_size(Point::ZERO, size), Color::RED) }.frame(height: 10)
                    Capsule().frame(height: 10)
                    Circle().frame(height: 10)
                    Color(.red).frame(height: 10)
                    Color(red: 1, green: 0.5, blue: 0, opacity: 0.5).frame(height: 10)
                    ColorPicker("a", selection: $color, supportsOpacity: false)
                    ContentUnavailableView("a", systemImage: "star", description: "b")
                    ControlGroup() { Button("a") {} }
                    DatePicker("a", selection: $date, in: Date(2026, 1, 1)..=Date(2026, 2, 1), displayedComponents: [.date])
                    DisclosureGroup("a", isExpanded: $on) { Text("b") }
                }
                Group {
                    Divider()
                    EditButton()
                    Ellipse().frame(height: 10)
                    ForEach([1, 2], id: |n| *n) { |n| Text("{n}") }
                    Form() { Text("a") }.frame(height: 50)
                    Gauge(value: self.x.get(), in: 0.0..=1.0) { Text("a") }
                    GeometryReader() { |g| Text("{g.size.width}") }.frame(height: 10)
                    GlassEffectContainer(spacing: 4) { Text("a").glassEffect() }
                    Grid(alignment: .leading, horizontalSpacing: 4, verticalSpacing: 4) { GridRow(alignment: .top) { Text("a") } }
                    Group() { Text("a") }
                    GroupBox("a") { Text("b") }
                    HStack(alignment: .top, spacing: 4) { Text("a") }
                    KeyframeAnimator(initialValue: 1.0, trigger: self.n.get(), repeating: false) { |x| Text("a").opacity(x) } keyframes: { |_|
                        KeyframeTrack() { LinearKeyframe(0.5, duration: 0.1); CubicKeyframe(1.0, duration: 0.1); MoveKeyframe(0.2); SpringKeyframe(1.0, duration: 0.2, spring: .bouncy) }
                    }
                    Label("a", systemImage: "star")
                    Label { Text("a") } icon: { Circle().fill(.tint) }
                    LabeledContent("a", value: "b")
                    LazyHGrid(rows: [GridItem::Flexible], alignment: .top, spacing: 4) { Text("a") }.frame(height: 20)
                    LazyHStack(alignment: .top, spacing: 4, pinnedViews: [.sectionHeaders]) { Text("a") }.frame(height: 20)
                    LazyVGrid(columns: [GridItem(.flexible()), GridItem(.fixed(20)), GridItem(.adaptive(minimum: 20))], alignment: .leading, spacing: 4) { Text("a") }
                    LazyVStack(alignment: .leading, spacing: 4, pinnedViews: [.sectionFooters]) { Text("a") }
                    LinearGradient(colors: [.red, .blue], startPoint: .top, endPoint: .bottom).frame(height: 10)
                    Link("a", destination: "https://example.com")
                    List(items.clone(), id: |i| i.name) { |i| Text(i.name) }.frame(height: 50)
                    List(items.clone(), children: |i| i.children.clone(), selection: $one) { |i| Text(i.name) }.frame(height: 50)
                }
                Group {
                    Menu("a", systemImage: "star") { Button("b") {} }
                    NavigationStack(path: $path) { NavigationLink("a", value: 1) }.frame(height: 100)
                    NavigationSplitView(columnVisibility: $columns, preferredCompactColumn: $column) { Text("a") } detail: { Text("b") }.frame(height: 100)
                    OutlineGroup(items, children: |i| i.children.clone()) { |i| Text(i.name) }
                    Path(|_| BezPath::new())
                    PhaseAnimator([0.0, 1.0], trigger: self.n.get()) { |x| Text("a").opacity(x) } animation: { |_| .bouncy }
                    PhotosPicker("a", selection: $photo, matching: .images)
                    PhotosPicker("a", selection: $photos, maxSelectionCount: 3)
                    Picker("a", selection: $n) { Text("b").tag(1) }
                    Picker(selection: $n, options: [(1, "b"), (2, "c")])
                    ProgressView("a", value: self.x.get(), total: 2.0)
                    RadialGradient(colors: [.red, .blue], center: .center, startRadius: 1, endRadius: 10).frame(height: 10)
                    Rectangle().frame(height: 10)
                    RoundedRectangle(cornerRadius: 4).frame(height: 10)
                    ScrollViewReader() { |proxy| Button("a") { proxy.scroll_to(1, None) } }
                    Section("a", isExpanded: $on, footer: "b") { Text("c") }
                    SecureField("a", text: $text)
                    ShareLink("a", item: "b")
                    ShareLink(items: vec!["a", "b"])
                    Slider(value: $x, in: 0.0..=1.0, step: 0.1, onEditingChanged: |_| {})
                    Slider(value: $x)
                    Spacer(minLength: 4)
                    Stepper("a", value: $n, in: 0..=5, step: 1, onEditingChanged: |_| {})
                    Stepper("a", onIncrement: { self.n += 1 }, onDecrement: { self.n -= 1 })
                }
                Group {
                    TabView(selection: $n) { Tab("a", systemImage: "star") { Text("b") }.tag(1); Tab("s", systemImage: "star", value: 2, role: .search) { Text("b") } }.frame(height: 100)
                    TextEditor(text: $text).frame(height: 30)
                    TextField("a", text: $text, prompt: "b", axis: .vertical)
                    TextField("a", value: $x, format: .number)
                    TimelineView(.everyMinute) { |_| Text("a") }
                    Toggle("a", isOn: $on)
                    UnevenRoundedRectangle(topLeadingRadius: 1, bottomLeadingRadius: 2, bottomTrailingRadius: 3, topTrailingRadius: 4).frame(height: 10)
                    VStack(alignment: .leading, spacing: 4) { Text("a") }
                    ViewThatFits(in: .horizontal) { Text("a") }
                    ZStack(alignment: .top) { Text("a") }
                    ZoomView(in: 1.0..=5.0) { Text("a") }.frame(height: 20)
                    Text(AttributedString(markdown: "**a**"))
                    Rectangle().stroke(.red, style: StrokeStyle(lineWidth: 1, lineCap: .round, lineJoin: .round, miterLimit: 1, dash: [1, 2], dashPhase: 1)).frame(height: 10)
                }
            }
        }
    }
}

#[view]
struct Modifiers {
    #[state(false)]
    on: bool,
    #[state(1)]
    n: i32,
    #[state(None)]
    one: Option<i32>,
    #[state]
    text: String,
    #[state(None)]
    file: Option<std::path::PathBuf>,
    #[state(None)]
    photo: Option<PhotosPickerItem>,
    #[state(Vec::new())]
    photos: Vec<PhotosPickerItem>,
    #[state(PresentationDetent::MEDIUM)]
    detent: PresentationDetent,
    #[state(ScrollPosition::default())]
    position: ScrollPosition,
    #[focus_state]
    typing: bool,
    #[focus_state]
    field: Option<i32>,
    #[accessibility_focus_state]
    heard: bool,
    #[accessibility_focus_state]
    hears: Option<i32>,
    #[gesture_state(0.0)]
    pull: f64,
    #[namespace]
    space: Namespace,
}
impl View for Modifiers {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                ScrollView {
                    Group {
                        Text("a").accessibilityAction(named: "b") {}.accessibilityAction(.escape) {}.accessibilityAddTraits(.isButton).accessibilityRemoveTraits(.isButton)
                        Text("a").accessibilityElement(children: .combine).accessibilityFocused($heard).accessibilityFocused($hears, equals: 1)
                        Text("a").accessibilityHidden(true).accessibilityHint("b").accessibilityIdentifier("c").accessibilityLabel("d").accessibilitySortPriority(1).accessibilityValue("e")
                        Text("a").alert("b", isPresented: $on, message: "c", buttons: [])
                        Text("a").alert("b", isPresented: $on, message: "c") { Button("d") {} }
                        Text("a").allowsHitTesting(false).animation(.default, value: self.n.get()).aspectRatio(1.0, contentMode: .fit)
                        Text("a").background(.red, in: .capsule).background(alignment: .top) { Color.red }.badge(1).blendMode(.multiply).blur(radius: 1).border(.red, width: 1)
                        Text("a").bold().italic().underline(true, pattern: .dot, color: .red).strikethrough(true, pattern: .dash, color: .red)
                        Text("a").brightness(0.1).colorInvert().colorMultiply(.red).compositingGroup().contrast(1.0).grayscale(0.1).hueRotation(.degrees(1)).saturation(1.0)
                        Button("a") {}.buttonBorderShape(.capsule).buttonRepeatBehavior(.enabled).buttonStyle(.bordered).controlSize(.large).disabled(true)
                        Text("a").clipShape(Circle()).clipped().contentShape(Circle())
                        Text("a").confirmationDialog("b", isPresented: $on, titleVisibility: .visible) { Button("c") {} }
                        Text("a").containerRelativeFrame(.horizontal, count: 3, span: 1, spacing: 8)
                        ScrollView(.horizontal) { Text("a") }.contentMargins(.horizontal, 4).defaultScrollAnchor(.bottom).scrollDisabled(true).scrollDismissesKeyboard(.immediately).scrollIndicators(.hidden).scrollTargetBehavior(.paging)
                    }
                    Group {
                        Text("a").contentTransition(.numericText())
                        Text("a").contextMenu() { Button("b") {} }
                        Text("a").draggable("b").dropDestination(for: String) { |_, _| true }
                        Text("a").dynamicTypeSize(.large)
                        Text("a").fileExporter(isPresented: $on, item: "b", contentType: .plainText, defaultFilename: "c") { |_| }
                        Text("a").fileImporter(isPresented: $on, allowedContentTypes: [.pdf], allowsMultipleSelection: true) { |_| }
                        Text("a").fixedSize(horizontal: true, vertical: false)
                        TextField("a", text: $text).focused($typing).autocorrectionDisabled().keyboardType(.emailAddress).submitLabel(.next).onSubmit() {}
                        TextField("a", text: $text).focused($field, equals: 1).textContentType(.name).textFieldStyle(.roundedBorder).textInputAutocapitalization(.never)
                        Text("a").font(.body).fontDesign(.serif).fontWidth(.condensed).fontWeight(.bold).foregroundStyle(.red)
                        Text("a").frame(minWidth: 1, idealWidth: 2, maxWidth: 30, minHeight: 1, idealHeight: 2, maxHeight: 30, alignment: .top).frame(width: 10, height: 10)
                        Text("a").fullScreenCover(isPresented: $on, onDismiss: {}) { Text("b") }
                        Text("a").fullScreenCover(item: $one, onDismiss: {}) { |i| Text("{i}") }
                        Text("a")
                            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .global).updating($pull) { |v, pull, _| *pull = v.translation.x })
                            .highPriorityGesture(TapGesture(count: 2).onEnded { |_| })
                            .simultaneousGesture(LongPressGesture(minimumDuration: 1, maximumDistance: 1).onEnded { |_| })
                            .gesture(MagnifyGesture(minimumScaleDelta: 1).onEnded { |_| })
                            .gesture(RotateGesture(minimumAngleDelta: .degrees(1)).onEnded { |_| })
                            .gesture(SpatialTapGesture(count: 1, coordinateSpace: .local).onEnded { |_| })
                        GlassEffectContainer { Text("a").glassEffect(.regular, in: .capsule).glassEffectID(1, in: self.space) }
                        Grid { GridRow { Text("a").gridCellAnchor(.top).gridCellColumns(2).gridColumnAlignment(.leading) } }
                    }
                    Group {
                        Text("a").id(1).ignoresSafeArea(.keyboard, edges: .bottom).interactiveDismissDisabled(true)
                        Text("a").keyframeAnimator(initialValue: 1.0, trigger: self.n.get(), repeating: false) { |v, x| v.opacity(x) } keyframes: { |_| KeyframeTrack() { LinearKeyframe(1.0, duration: 0.1) } }
                        Label("a", systemImage: "star").labelStyle(.iconOnly).layoutPriority(1).lineLimit(2, reservesSpace: true).multilineTextAlignment(.center)
                        List { Text("a").listRowBackground(.red).listRowInsets(EdgeInsets(top: 1, leading: 1, bottom: 1, trailing: 1)).listRowSeparator(.hidden, edges: .top) }.listStyle(.plain).frame(height: 40)
                        Text("a").mask(alignment: .top) { Circle() }
                        Text("a").matchedGeometryEffect(id: 1, in: self.space, properties: .frame, anchor: .center, isSource: true).matchedTransitionSource(id: 1, in: self.space)
                        Menu("a") { Button("b") {} }.menuOrder(.fixed)
                        Text("a").offset(x: 1, y: 1).onAppear() {}.onDisappear() {}.onChange(of: self.n.get()) { |_, _| }
                        Text("a").onNotificationResponse() { |_| }.onOpenURL() { |_| }
                        Text("a").onLongPressGesture(minimumDuration: 1, maximumDistance: 1) {}.onTapGesture(count: 2) {}
                        Text("a").opacity(0.5).overlay(.red, alignment: .top).padding(.horizontal, 4)
                        Text("a").phaseAnimator([0.0, 1.0], trigger: self.n.get()) { |v, x| v.opacity(x) }
                        Text("a").photosPicker(isPresented: $on, selection: $photo, matching: .images)
                        Text("a").photosPicker(isPresented: $on, selection: $photos, maxSelectionCount: 2, matching: .images)
                        Picker("a", selection: $n) { Text("b").tag(1) }.pickerStyle(.segmented)
                        Text("a").popover(isPresented: $on) { Text("b") }
                        Text("a").position(x: 1, y: 1).preferredColorScheme(.light)
                        Text("a").quickLookPreview($file)
                        Text("a").refreshable() {}
                        Text("a").redacted(reason: .placeholder).unredacted().privacySensitive().zIndex(1)
                        Button("a") {}.keyboardShortcut("s", modifiers: [.command, .shift]).hoverEffect(.lift).onHover() { |_| }
                        Button("a") {}.keyboardShortcut(.defaultAction).hoverEffect()
                        Button("a") {}.keyboardShortcut(.upArrow).redacted(reason: if self.on.get() { .placeholder } else { [] })
                        Text("a").onGeometryChange(for: f64) { |g| g.size.width } action: { |_| }.onGeometryChange(of: |g| g.size) { |_| }
                        List { Text("a") }.listRowSpacing(4).listSectionSpacing(.compact).scrollContentBackground(.hidden).frame(height: 40)
                        List { Section("a") { Text("b") }.listSectionSpacing(4) }.frame(height: 40)
                        ScrollView { Text("a") }.safeAreaPadding(.horizontal, 4).scrollClipDisabled().frame(height: 40)
                            .onScrollGeometryChange(for: bool) { |g| g.content_offset.y > 1.0 } action: { |_, _| }
                            .onScrollGeometryChange(of: |g| g.content_size) { |_, _| }
                            .onScrollPhaseChange() { |_, new| if new.is_scrolling() {} }
                            .onScrollPhaseChange { |_, _, context| _ = context.velocity }
                        Text("a").foregroundStyle(.linearGradient(colors: [.red, .blue], startPoint: .leading, endPoint: .trailing)).background(.blue.gradient)
                        Text("a").rotation3DEffect(.degrees(1), axis: (0.0, 1.0, 0.0), anchor: .center, anchorZ: 0, perspective: 1).rotationEffect(.degrees(1), anchor: .top)
                    }
                    Group {
                        ScrollView { Text("a") }.safeAreaInset(edge: .bottom, alignment: .trailing, spacing: 4) { Text("b") }.frame(height: 50)
                        ScrollView { Text("a") }.safeAreaInset(edge: .leading, alignment: .top) { Text("b") }.frame(height: 50)
                        Text("a").scaleEffect(1.1, anchor: .top).scaleEffect(x: 1, y: 2).scaledToFill().scaledToFit()
                        ScrollView { ForEach(0..3) { |i| Text("{i}") } }.scrollPosition(id: $one, anchor: .top).frame(height: 50)
                        ScrollView { Text("a") }.scrollPosition($position).frame(height: 50)
                        Text("a").sensoryFeedback(.success, trigger: self.n.get()).shadow(color: .red, radius: 1, x: 1, y: 1)
                        Text("a").sheet(isPresented: $on, onDismiss: {}) { Text("b").presentationDetents([.medium, .large], selection: $detent).presentationDragIndicator(.visible).presentationBackground(.yellow).presentationCornerRadius(20) }
                        Text("a").sheet(item: $one, onDismiss: {}) { |i| Text("{i}") }
                        List { Text("a").swipeActions(edge: .leading, allowsFullSwipe: false) { Button("b") {} } }.frame(height: 50)
                        TabView { Text("a").tabItem("b", systemImage: "star").tag(1) }.tabViewStyle(.page).frame(height: 50)
                        Image(systemName: "star").symbolEffect(.bounce.down, value: self.n.get()).symbolEffect(.pulse)
                        Image(systemName: "star").symbolEffect(.rotate.counterClockwise, isActive: self.on.get()).foregroundStyle(.tint)
                        Text("a").task(id: self.n.get()) {}
                        Image(systemName: "star").imageScale(.large)
                        Text("a").tint(.red).transition(.opacity)
                        Toggle("a", isOn: $on).toggleStyle(.button)
                        Text("a").transition(.asymmetric(insertion: .move(edge: .leading), removal: .push(from: .top)))
                        Text("a").transition(.offset(x: 1, y: 1)).transition(.scale(scale: 0.5, anchor: .top))
                    }
                }
                .navigationTitle("a")
                .navigationBarTitleDisplayMode(.inline)
                .navigationDestination(for: i32) { |i| Text("{i}") }
                .navigationDestination(isPresented: $on) { Text("b") }
                .navigationDestination(item: $one) { |i| Text("{i}") }
                .navigationTransition(.zoom(sourceID: 1, in: self.space))
                .searchable(text: $text, isPresented: $on, prompt: "b")
                .searchScopes($n, activation: .onTextEntry) { Text("c").tag(1) }
                .toolbar { ToolbarItem(placement: .bottomBar) { Text("a") }; ToolbarSpacer(.flexible, placement: .bottomBar) }
            }
            NavigationSplitView { Text("a").navigationSplitViewColumnWidth(min: 200, ideal: 260, max: 320) } detail: { Text("b") }.navigationSplitViewStyle(.balanced)
        }
    }
}

#[view]
struct Sunrise {
    at: Coordinate,
    on: Date,
}
impl View for Sunrise {
    fn body(self) -> impl View {
        ui! { Text("{self.at.latitude}, {self.on.day()}") }
    }
}

/// What only the bar of a page shows.
fn bars() -> impl View {
    ui! {
        NavigationStack {
            Text("a").navigationTitle("a").navigationSubtitle("b").toolbarTitleMenu() { Button("a") {} }
                .toolbarBackground(.red, for: .navigationBar).toolbarBackgroundVisibility(.visible, for: .navigationBar, .tabBar)
                .toolbarColorScheme(.dark, for: .navigationBar)
        }
    }
}

/// Values with labels, which are not views.
fn values() -> impl View {
    ui! {
        Text("a").font(.custom("Pacifico", size: 12, relativeTo: .title)).font(.custom("Pacifico", fixedSize: 12)).font(.system(size: 12, weight: .bold, design: .serif))
        Text("a").animation(.bouncy(duration: 1), value: 1).animation(.easeIn(duration: 1), value: 1).animation(.easeInOut(duration: 1), value: 1)
        Text("a").animation(.easeOut(duration: 1), value: 1).animation(.linear(duration: 1), value: 1).animation(.smooth(duration: 1), value: 1)
        Text("a").animation(.snappy(duration: 1), value: 1).animation(.spring(response: 1, dampingFraction: 1), value: 1).animation(.spring(duration: 1, bounce: 0.2), value: 1)
        Button("a") {}.buttonBorderShape(.roundedRectangle(radius: 4)).glassEffect(.regular, in: .rect(cornerRadius: 4))
        Text("a").environment(Locale(identifier: "vi"))
        Text("a").environment(Locale("vi"))
        AsyncImage(url: UrlRequest(url: "a", cachePolicy: .returnCacheDataElseLoad, timeout: std::time::Duration::from_secs(1)))
        Sunrise(Coordinate(latitude: 1.0, longitude: 2.0), Date(2026, 1, 2))
        Text(LocalizedStringResource("a"))
    }
}

#[test]
fn every_label_works() {
    TestApp::new(Views);
    TestApp::new(Modifiers);
    TestApp::new(bars);
    TestApp::new(values);
}

#[test]
fn every_label_is_tried_here() {
    let known = include_str!("../../rustui-macros/src/check.rs");
    let known = &known[known.find("const KNOWN").unwrap()..known.find("const CONTAINERS").unwrap()];
    let here = include_str!("labels.rs");
    // Charts are in `content.rs`, maps in a crate of their own, and pictures need files.
    let elsewhere = [".interpolation(_:)", ".renderingMode(_:)", ".mapStyle(_:)", ".foregroundStyle(_:by:)", ".position(x:y:by:)", "LineStyle(pattern:color:)"];
    let mut missing = Vec::new();
    for entry in known.split('"').skip(1).step_by(2).filter(|e| e.contains('(') && !elsewhere.contains(e)) {
        let (name, labels) = entry.trim_end_matches(')').split_once('(').unwrap();
        // `Animation.bouncy(..)` is written `.bouncy(..)`.
        let name = name.rsplit('.').next().unwrap();
        let calls: Vec<&str> = here.match_indices(&format!("{name}(")).map(|(i, _)| arguments(&here[i + name.len()..])).collect();
        let tried = |label: &str| calls.iter().any(|c| c.contains(&format!("{label}:")));
        missing.extend(labels.split_terminator(':').filter(|l| *l != "_" && *l != "image" && !tried(l)).map(|l| format!("{name}({l}:)")));
        if calls.is_empty() && !here.contains(&format!(" {name} {{")) {
            missing.push(name.into());
        }
    }
    assert!(missing.is_empty(), "not tried: {missing:?}");
}
/// Up to the parenthesis that closes the first one.
fn arguments(text: &str) -> &str {
    let mut depth = 0;
    let end = text.char_indices().find(|(_, c)| {
        depth += i32::from(*c == '(') - i32::from(*c == ')');
        depth == 0
    });
    end.map_or(text, |(i, _)| &text[..i])
}
