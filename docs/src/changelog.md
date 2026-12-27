# Changelog

What changes for people who write apps with RustUI. [Contributing](contributing.md) says how versions are counted.

## Not released yet

### New

- **Android has what iOS has,** in an activity of RustUI's own: the keyboard with suggestions and input methods, TalkBack, text sizes, links that open the app, state that is kept, sharing, the clipboard, haptics and the network. Photos, files, secrets, notifications, the camera, location, fingerprints, web pages and videos work there too. Maps and notifications from a server do not yet. It has been tried in the emulator with Android 17, not on phones.
- The back gesture of Android moves pages and sheets with the finger.
- `rustui::android_kit` calls Java from Rust, `AndroidViewRepresentable` shows views of Android, and crates can bring Java of their own. See [Calling iOS and Android](native.md).
- `cargo rustui android` finds Java by itself, takes `--logs` and `--stats`, and makes an icon that has the shape of the launcher.
- What is in front and where content goes: `.zIndex`, `.safeAreaPadding`, `.safeAreaInset(edge: .leading)` and `.trailing`, `.scrollClipDisabled`.
- Placeholders: `.redacted(reason: .placeholder)`, `.unredacted`, `.privacySensitive`, and `#[environment] reasons: RedactionReasons`.
- Lists: `.listRowSpacing`, `.listSectionSpacing`, `.scrollContentBackground(.hidden)`.
- `.onScrollGeometryChange` and `.onScrollPhaseChange` say how far a scroll view is and why it moves.
- Gradients on text and icons with `.foregroundStyle`, also written `.linearGradient(..)`, and `Color.blue.gradient`.
- `#[layout]` lets a `Layout` of your own take views in braces: `Flow(spacing: 8) { .. }`.
- `.keyboardShortcut`, `.onHover` and `.hoverEffect`, for iPads with a keyboard or a trackpad and in windows. Tests have `press_keys` and `hover`.
- `.presentationBackground`, `.presentationCornerRadius`, `Image(.logo).renderingMode(.template)` and `.interpolation(.none)`.
- Example apps: notes, news from Wikipedia, and a chat. Guides, a table that compares RustUI with SwiftUI, and pictures of the components.
- `.defaultScrollAnchor(.bottom)` starts scroll views at their end and keeps them there, as in a chat.
- `.contentShape`, `.scrollDisabled`, `.scrollIndicators(.hidden)`, `.buttonStyle(.borderless)`.
- Tabs can be chosen by a value of any type: `Tab("Home", systemImage: "house", value: Place::Home)`, or `.tag(..)` with `.tabViewStyle(.page)`.
- `ContentUnavailableView { Label(..) } description: { .. } actions: { .. }`.
- `prompt:` for text fields, `alignment:` for lazy grids, `alignment:` and `spacing:` for `.safeAreaInset`.
- A layout in a variable takes views in braces: `layout { .. }`.
- `Color(red: 1, green: 0.5, blue: 0)`, `GridItem(.flexible())`, `Color.quaternary`, `Color.background`.
- `Task` is part of the prelude.
- Views of your own take actions with parameters in braces: `Composer { |text| self.send(text) }`.
- Bars: `.navigationSubtitle`, `.toolbarTitleMenu { .. }`, `.toolbarBackground(.orange, for: .navigationBar)`, `.toolbarBackgroundVisibility` and `.toolbarColorScheme`.
- `ToolbarItem(placement: .primaryAction)`, `.cancellationAction` and `.confirmationAction`, and `Button("Cancel", role: .cancel) { .. }`, which has its place in alerts and is not shown in dialogs.
- `.imageScale(.small)`, `.controlSize(.mini)` and `.controlSize(.extraLarge)`.
- `.symbolEffect(.bounce, value: likes)`, `.symbolEffect(.pulse)` and `.symbolEffect(.rotate, isActive: loading)` for icons.
- `.foregroundStyle(.tint)`, and `.tint` wherever a colour goes.
- `Slider(value: $x)` goes from 0 to 1. `Label { .. } icon: { .. }` has any view as its icon.
- Segmented pickers are higher with `.controlSize(.large)`.
- `ui!` takes views in parentheses: `(Text("a") + Text("b")).bold()`.

### Changed

- **Sizes and distances are those of iOS 27.3, measured again.** Lines of text, icons, buttons, fields, pickers, gauges, sheets, alerts, menus and bars have moved by up to some points; pictures that tests compare have to be made again.
- **Large views compile quickly.** A page with ten modifiers around it could take the compiler minutes and gigabytes, as every modifier with a closure doubled the type of the view. `EnvModified` and `Hooked` have one type parameter less.
- The label of a `DatePicker` with wheels is beside them, except in lists. Its days go round too, the hours change morning and evening, and what cannot be chosen is pale.
- Glass is as opaque at every size as on iOS, and so are the rows of a list on a glass sheet.
- **Stacks without a `spacing:` look at what they hold:** texts are closer to each other than other views, as in SwiftUI. Give a number where it has to be 8.
- **A shadow is one for everything that is drawn,** so text throws one on its own background. `.compositingGroup()` before `.shadow` makes it one for all.
- `.imageScale`, not only the font, decides how large icons in a `Label` are; those in lists are large.
- Scrolling starts after the first ten points of a drag, which are lost, as on iOS.
- Buttons and the search field of pages on the iPhone Duo are in the column beside the page, and lists end where it begins.
- Menus of buttons in the lower half of the screen open upwards.
- **A colour or a gradient as a view ends where the safe area does,** as in SwiftUI. Give it `.ignoresSafeArea()` where it is to fill the screen. `.background(.red)` still reaches the edges by itself, but views in braces do not: `.background { Color.red }`.
- **`.foregroundStyle` decides the colour of buttons, links and menus too,** on them and around them. They kept their tint before.
- `.safeAreaInset` makes a view only as large as it is with its bar. It took all the space before.
- A `TextEditor` has a background, which `.scrollContentBackground(.hidden)` takes away.
- **Actions copy what they use.** That goes for `self` as a whole, so that they can call its methods, and for what `ForEach`, `if let`, `match` and `let` in `ui!` give a name. Such values have to be `Clone`.
- **Colours have Apple's names:** `.systemGroupedBackground`, `.secondarySystemGroupedBackground`, `.systemFill`, `.secondarySystemFill`, `.tertiarySystemFill` and `.quaternarySystemFill` were called the same without `system`.
- **`rustui::views_api` is `rustui::views`.**
- `.confirmationDialog` hides its title unless it has `titleVisibility: .visible`, and `.safeAreaInset` leaves 8 points of space, as in SwiftUI.
- Fields of a view that are `f64` take whole numbers too: `Face(size: 52)`.
- `ShareLink("Share", item: x)` has an icon, as in SwiftUI.
- RustUI needs Rust 1.96.

### Fixed

- `ShareLink` with a picture from `resources/images` shares the picture. It shared an empty file.
- Turning the wheel of the months past December no longer turns it all the way back.
- A popover and a menu are no longer darker because of their own shadow.
- No line is left above a row that is swiped.
- The bullets of a `SecureField` are where they are on iOS, and as large.
- The search key of the keyboard is disabled as long as the search field is empty.
- Sheets with a height are where they are on iOS, and dark ones are lighter than the page.
- Pages scroll where they are seen between the buttons of a toolbar.
- The indicator of a scroll view is as long as on iOS, and at the edge of the screen on the iPhone Duo.
- Content of a horizontal scroll view goes on to the edge of the screen, and what is seen past the frame of a scroll view can be touched.
- A bar of `.safeAreaInset` in the middle of a screen no longer lets the content go on over what is below it.
- Gradients blend their colours as SwiftUI does, without getting darker in between.
- The section after a footer in a list is as close to it as on iOS.
- A selection that code sets in a `NavigationSplitView` opens the page on a phone, and dropping it closes the page.
- Holding a row of a list beside its text opens its `.contextMenu`.
- Cells of a lazy grid can be as high as the highest of their row.
- Bars take the colour of a `.background(..)` behind a scroll view.
- What goes away on a page behind another one is not drawn over that.
- VoiceOver reads the badge of a row once.
- `#[state_object(..)]` can use fields that are not `Copy`; `ForEach` can go through borrowed data; `"{Image(systemName: \"plus\")}"` works in text.
- `.alert(.., message: "..")` with buttons in braces, `Button(.., action: { .. })`, and the labels of some other views, which were known but did not work.
- Sizes that are infinite, negative or not a number are ignored, and no longer spoil the layout around them.
- Undoing in a long text takes a limited amount of memory.

## 0.1.0

The first version. It was not published.
