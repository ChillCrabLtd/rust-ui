# SwiftUI and RustUI

RustUI has the syntax, the names and the behaviour of SwiftUI wherever that is possible in Rust. This page says where it is the same, where it is different and why, and what is missing. The measure is SwiftUI on iOS 27.

A test checks the names: what is called the same here exists under that name, and what is called missing does not. Names are those of SwiftUI. Inside `ui!` you write them as they are; in plain Rust, `.cornerRadius` is `.corner_radius`.

## The language

| SwiftUI | RustUI | |
| --- | --- | --- |
| `struct Card: View { var title: String }` | `#[view] struct Card { title: String }` and `impl View for Card` | |
| `var body: some View { .. }` | `fn body(self) -> impl View { ui! { .. } }` | Rust has no result builders; the macro takes their place |
| `Card(title: "a")` | `Card("a")`, or with the label | Labels are checked, and can be left out |
| `@State private var n = 0` | `#[state(0)] n: i32` | |
| reading `n` | `self.n.get()`, or `"{self.n}"` in text | A state is a handle to its value, since `body` can only read |
| `n += 1` in an action | `self.n += 1` in `ui!`, `self.n.set(..)` or `.update(..)` elsewhere | |
| `@Binding`, `$n` | `#[binding]`, `$n` | The same |
| `@Observable class Cart` | `#[observable] struct Cart` | Copies share their values, as those of a class do |
| `@State var cart = Cart()` | `#[state_object] cart: Cart` | |
| `@Bindable` | not needed | `$cart.name` works on every model |
| `@Environment(\.dismiss)` | `#[environment] dismiss: Dismiss` | Values go by their type, or by a key: `#[environment(Density)]` |
| `@AppStorage`, `@SceneStorage` | `#[app_storage("key", 1)]`, `#[scene_storage("key")]` | The key comes first |
| `@FocusState`, `@GestureState`, `@Namespace`, `@ScaledMetric` | `#[focus_state]`, `#[gesture_state(1.0)]`, `#[namespace]`, `#[scaled_metric(16)]` | The same |
| `@AccessibilityFocusState` | `#[accessibility_focus_state]` | The same |
| `@ViewBuilder let content: () -> Content` | a field `content: C` with `C: View` | |
| `extension View { func card() }` | a trait with `impl<V: View> Card for V` | |
| `"\(name)"` | `"{name}"` | Rust's own way |
| `ForEach(items) { item in .. }` | the same, or with `\|item\|` | |
| `.system(size: 12)`, `.leading`, `.red` | the same | |
| `#Preview { .. }` | `#[preview] fn name() -> impl View` | |
| `@main struct MyApp: App` | `rustui::app!(MyView())` | One window; there are no scenes to declare |
| `Task { await load() }` | `Task::new(async move { load().await })` | |

## Text

| SwiftUI | RustUI | |
| --- | --- | --- |
| `Text`, `Label`, `Link`, `AttributedString` | same | |
| `.font`, `.fontWeight`, `.fontDesign`, `.fontWidth`, `.bold`, `.italic`, `.monospacedDigit`, `.underline`, `.strikethrough` | same | |
| `.kerning`, `.tracking`, `.baselineOffset`, `.lineSpacing`, `.lineLimit`, `.truncationMode`, `.minimumScaleFactor`, `.textCase`, `.multilineTextAlignment`, `.textSelection` | same | |
| `Text(date, style: .time)` | `Text(date, format: .dateTime(date: .omitted, time: .shortened))` | The formats are `.number`, `.percent`, `.currency` and `.dateTime` |
| the font San Francisco | Inter | So that apps look the same on all systems. `.fontDesign(.serif)` and the like use the system's |
| `.allowsTightening`, `.textScale`, `.textRenderer` | — | Not done yet |
| `.foregroundStyle(.tint)` | the same | Also wherever else a colour goes: `.fill(.tint)`, `.background(.tint)` |
| `.foregroundStyle` with a gradient, `Color.blue.gradient` | the same | On text, icons and shapes. A material on text is not done yet, and shows the usual colour |

## Controls

| SwiftUI | RustUI | |
| --- | --- | --- |
| `Button`, `Toggle`, `Slider`, `Stepper`, `Picker`, `DatePicker`, `ColorPicker`, `Gauge`, `ProgressView`, `Menu`, `ControlGroup`, `LabeledContent`, `GroupBox`, `DisclosureGroup`, `EditButton`, `ShareLink`, `PhotosPicker` | same | |
| `.buttonStyle`, `.buttonBorderShape`, `.buttonRepeatBehavior`, `.controlSize`, `.toggleStyle`, `.labelStyle`, `.pickerStyle`, `.gaugeStyle`, `.progressViewStyle`, `.datePickerStyle`, `.disabled`, `.tint`, `.labelsHidden`, `.menuOrder` | same | |
| `struct MyStyle: ButtonStyle` | `.buttonStyle(::custom(\|c\| ..))`: `ButtonStyle::custom(..)` | A function instead of a type. The same for toggles, labels, gauges and progress |
| styles of your own for group boxes, labelled content, date pickers and menus | — | Not done yet |
| `Date` | a day and a time without a time zone | It is what a clock on the wall shows, which is what these controls need |
| `TextField`, `SecureField`, `TextEditor`, `.textFieldStyle`, `.keyboardType`, `.submitLabel`, `.onSubmit`, `.textContentType`, `.textInputAutocapitalization`, `.autocorrectionDisabled`, `.focused` | same | |
| `.defaultFocus` | — | It does nothing on iPhones and iPads in SwiftUI either |
| `.keyboardShortcut`, `.onHover` | same | For iPads with a keyboard or a trackpad, and in windows |
| `.hoverEffect` | same | Drawn by RustUI: the pointer itself keeps its shape |
| `.onKeyPress` | — | Not done yet; it needs views that have the focus without being text fields |

## Layout

| SwiftUI | RustUI | |
| --- | --- | --- |
| `HStack`, `VStack`, `ZStack`, `Spacer`, `Divider`, `Grid`, `GridRow`, `LazyVStack`, `LazyHStack`, `LazyVGrid`, `LazyHGrid`, `ViewThatFits`, `GeometryReader`, `AnyLayout`, `Group` | same | |
| `.frame`, `.padding`, `.offset`, `.position`, `.overlay`, `.background`, `.aspectRatio`, `.scaledToFit`, `.scaledToFill`, `.fixedSize`, `.layoutPriority`, `.alignmentGuide`, `.ignoresSafeArea`, `.safeAreaInset`, `.safeAreaPadding`, `.zIndex`, `.containerRelativeFrame`, `.onGeometryChange`, `.hidden` | same | |
| `GridItem(.flexible())`, `GridItem(.fixed(80))`, `GridItem(.adaptive(minimum: 80))` | the same | Without a spacing or an alignment of its own |
| `protocol Layout` | `trait Layout` | Without a cache. With `#[layout]` above the struct it takes views in braces: `Flow(spacing: 8) { .. }` |
| `.geometryGroup` | — | Not done yet |
| `.redacted`, `.unredacted`, `.privacySensitive`, `RedactionReasons` | same | Screens are not redacted by themselves when the app goes to the background |
| touches | A gesture counts in the whole frame of a view | In SwiftUI only where something is drawn, unless there is a `.contentShape` |
| `.contentShape` | same | |

## Lists and scrolling

| SwiftUI | RustUI | |
| --- | --- | --- |
| `List`, `Form`, `Section`, `ForEach`, `OutlineGroup`, `ScrollView`, `ScrollViewReader` | same | |
| `.listStyle`, `.listRowBackground`, `.listRowSeparator`, `.listRowInsets`, `.listRowSpacing`, `.listSectionSpacing`, `.badge`, `.swipeActions`, `.refreshable`, `.deleteDisabled`, `.moveDisabled`, `.tag` | same | |
| `.onDelete`, `.onMove` | same | `items.remove_at(&at)` and `items.move_to(&from, to)` do the work |
| `.scrollPosition`, `.scrollTargetBehavior`, `.scrollTargetLayout`, `.contentMargins`, `.scrollTransition`, `.scrollDismissesKeyboard`, `.scrollEdgeEffectStyle`, `.defaultScrollAnchor`, `.scrollDisabled`, `.scrollIndicators`, `.scrollContentBackground`, `.scrollClipDisabled`, `.onScrollGeometryChange` | same | |
| `.onScrollPhaseChange` | same | Without the phase `tracking`, and only told when the phase is another one |
| — | `ZoomView(in: 1.0..=5.0) { .. }` | Pictures that can be pinched. SwiftUI needs UIKit for that |

## Navigation and presentation

| SwiftUI | RustUI | |
| --- | --- | --- |
| `NavigationStack`, `NavigationLink`, `NavigationPath`, `NavigationSplitView`, `TabView`, `Tab`, `TabSection`, `ToolbarItem`, `ToolbarSpacer`, `ContentUnavailableView` | same | |
| `.navigationTitle`, `.navigationSubtitle`, `.navigationBarTitleDisplayMode`, `.navigationDestination`, `.navigationBarBackButtonHidden`, `.navigationTransition`, `.matchedTransitionSource`, `.toolbar`, `.toolbarTitleMenu`, `.toolbarBackground`, `.toolbarBackgroundVisibility`, `.toolbarColorScheme`, `.searchable`, `.searchScopes`, `.searchSuggestions`, `.searchCompletion`, `.tabItem`, `.tabViewStyle`, `.tabBarMinimizeBehavior`, `.tabViewBottomAccessory` | same | |
| `.sheet`, `.fullScreenCover`, `.popover`, `.alert`, `.confirmationDialog`, `.contextMenu`, `.presentationDetents`, `.presentationDragIndicator`, `.presentationBackground`, `.presentationCornerRadius`, `.interactiveDismissDisabled` | same | |
| `dismiss()` | `self.dismiss.call()` | A value cannot be called like a function in Rust |
| `NavigationPath` that can be saved | a `Vec` of your own enum | A list of any types cannot be read again |
| `.toolbarBackground` with a large title | The title stays | In SwiftUI on iOS 27.3 the background covers it |
| `.inspector` | — | Not done yet |

## Drawing, animation and gestures

| SwiftUI | RustUI | |
| --- | --- | --- |
| `Rectangle`, `RoundedRectangle`, `UnevenRoundedRectangle`, `Circle`, `Ellipse`, `Capsule`, `Path`, `Canvas`, `TimelineView`, `LinearGradient`, `RadialGradient`, `AngularGradient` | same | |
| `.opacity`, `.shadow`, `.blur`, `.mask`, `.clipShape`, `.clipped`, `.border`, `.blendMode`, `.brightness`, `.contrast`, `.saturation`, `.grayscale`, `.hueRotation`, `.colorInvert`, `.colorMultiply`, `.compositingGroup`, `.rotationEffect`, `.rotation3DEffect`, `.scaleEffect`, `.visualEffect` | same | |
| `.glassEffect`, `.glassEffectID`, `GlassEffectContainer` | same | Drawn by RustUI, so Android has it too |
| `withAnimation`, `.animation`, `.transition`, `.contentTransition`, `.matchedGeometryEffect`, `PhaseAnimator`, `KeyframeAnimator` | same | Springs and curves are measured against SwiftUI |
| `@Animatable` | `#[animatable]` | |
| `.gesture`, `.simultaneousGesture`, `.highPriorityGesture`, `.onTapGesture`, `.onLongPressGesture`, `TapGesture`, `SpatialTapGesture`, `LongPressGesture`, `DragGesture`, `MagnifyGesture`, `RotateGesture` | same | |
| `Color(red: 1, green: 0.5, blue: 0)` | same | Also `Color::hex(0xFF8000)`, and colours for light and dark in `resources/colors.toml` |
| `Image("photo")` | `Image(.photo)` | The compiler knows the names |
| `.resizable`, `.renderingMode`, `.interpolation`, `.imageScale` | same | |
| SF Symbols | over 100 icons with the same names | Apple's symbols may only be used on its platforms. Add your own as SVG files |
| `MeshGradient`, `.drawingGroup`, `.glassEffectUnion` | — | Not done yet |
| `.symbolEffect` with `.bounce`, `.pulse` and `.rotate` | same | An icon moves as a whole, and not in layers. The other effects are not done yet |
| `.sensoryFeedback`, `.draggable`, `.dropDestination` | same | Dragging works inside the app only |
| colours in Display P3 | sRGB | Wide colours cost memory in every frame, which has to be measured on devices first |

## Charts

| SwiftUI | RustUI | |
| --- | --- | --- |
| `Chart`, `BarMark`, `LineMark`, `AreaMark`, `PointMark`, `RuleMark`, `SectorMark` | same | |
| `.chartXAxis`, `.chartYAxis`, `.chartLegend`, `.chartXScale`, `.chartYScale`, `.chartXAxisLabel`, `.chartXSelection`, `.chartAngleSelection`, `.chartForegroundStyleScale` | same | Axes can be hidden, but not changed in detail |
| `.chartScrollableAxes`, `.chartOverlay`, `Chart3D` | — | Not done yet |

## Data, tasks and the environment

| SwiftUI | RustUI | |
| --- | --- | --- |
| `.task`, `.onAppear`, `.onDisappear`, `.onChange`, `.onOpenURL`, `.id`, `.equatable`, `.environment`, `.preference`, `.onPreferenceChange`, `PreferenceKey`, `EnvironmentKey` | same | |
| `.onChange(of: x) { old, new in }` | always with both values | |
| `scenePhase`, `locale`, `colorScheme`, `horizontalSizeClass`, `dynamicTypeSize`, `layoutDirection`, `openURL`, `accessibilityReduceMotion` | `ScenePhase`, `Locale`, `ColorScheme`, `HorizontalSizeClass`, `DynamicTypeSize`, `LayoutDirection`, `OpenUrlAction`, `AccessibilityReduceMotion` | Types instead of key paths |
| `URLSession.shared.data(for:)` | `UrlSession::shared().data(request).await` | |
| `AsyncImage` | same | |
| `.fileImporter`, `.fileExporter`, `.photosPicker`, `.quickLookPreview` | same | On iOS and, for files, on a Mac |
| `UIViewRepresentable`, `UIViewControllerRepresentable` | same | [Calling iOS and Android](native.md) |
| SwiftData, Core Data | — | Use any crate, such as `serde` with files or `rusqlite` |
| `WidgetKit`, Live Activities, App Intents | — | iOS runs these outside of the app, and only with SwiftUI |

## Accessibility

| SwiftUI | RustUI | |
| --- | --- | --- |
| `.accessibilityLabel`, `.accessibilityValue`, `.accessibilityHint`, `.accessibilityHidden`, `.accessibilityIdentifier`, `.accessibilityAddTraits`, `.accessibilityRemoveTraits`, `.accessibilityElement`, `.accessibilityAction`, `.accessibilityAdjustableAction`, `.accessibilitySortPriority`, `.accessibilityFocused`, `.dynamicTypeSize` | same | VoiceOver on iOS, TalkBack on Android |
| `.accessibilityRotor`, `.accessibilityRepresentation`, `.accessibilityChartDescriptor` | — | Not done yet |

## Android

SwiftUI has no Android, so there is nothing to compare. RustUI draws the same interface there. The keyboard, TalkBack and the functions of the system are connected, apart from maps and notifications from a server. It has been tried in the emulator, not on phones; the [roadmap](https://github.com/ChillCrabLtd/rust-ui/blob/main/TODO.md) lists what is still missing.
