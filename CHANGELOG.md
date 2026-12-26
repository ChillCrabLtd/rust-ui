# Changelog

What changes for people who write apps with RustUI. [CONTRIBUTING.md](CONTRIBUTING.md) says how versions are counted.

## Not released yet

### New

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

- **Actions copy what they use.** That goes for `self` as a whole, so that they can call its methods, and for what `ForEach`, `if let`, `match` and `let` in `ui!` give a name. Such values have to be `Clone`.
- **Colours have Apple's names:** `.systemGroupedBackground`, `.secondarySystemGroupedBackground`, `.systemFill`, `.secondarySystemFill`, `.tertiarySystemFill` and `.quaternarySystemFill` were called the same without `system`.
- **`rustui::views_api` is `rustui::views`.**
- `.confirmationDialog` hides its title unless it has `titleVisibility: .visible`, and `.safeAreaInset` leaves 8 points of space, as in SwiftUI.
- Fields of a view that are `f64` take whole numbers too: `Face(size: 52)`.
- `ShareLink("Share", item: x)` has an icon, as in SwiftUI.
- RustUI needs Rust 1.96.

### Fixed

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
