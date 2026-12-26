# Changelog

What changes for people who write apps with RustUI. [CONTRIBUTING.md](CONTRIBUTING.md) says how versions are counted.

## Not released yet

### New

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

### Changed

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
