# Layout

A parent offers its children a size, each child chooses its own, and the parent puts them in place. This is how SwiftUI does it, so what you know from there is true here.

## Stacks

<!-- view: -->
```rust
HStack(alignment: .top, spacing: 12) {
    Image(systemName: "star.fill").foregroundStyle(.yellow)
    VStack(alignment: .leading, spacing: 4) {
        Text("Title").font(.headline)
        Text("Below it").foregroundStyle(.secondary)
    }
    Spacer()
    Text("At the end")
}
.padding(16)
```

- `HStack` puts views side by side, `VStack` below each other and `ZStack` on top of each other.
- `Spacer()` takes what is left.
- Text is as large as its words. A colour or a shape takes all it is offered.

## Sizes

<!-- view: -->
```rust
Text("Exactly this large").frame(width: 200, height: 44)
Text("As wide as possible").frame(maxWidth: .infinity, alignment: .leading)
Color.orange.aspectRatio(16.0 / 9.0, contentMode: .fit)
Text("Half of the width of the window").containerRelativeFrame(.horizontal, count: 2, span: 1, spacing: 0)
```

Order matters. `.padding().background(.orange)` colours the space around the text as well, `.background(.orange).padding()` does not.

`.background { .. }` and `.overlay { .. }` put views behind or in front of a view, which alone decides the size.

## Scrolling and lazy stacks

<!-- view: -->
```rust
ScrollView {
    LazyVStack(spacing: 8) {
        ForEach(0..10_000) { |i|
            Text("Row {i}").frame(maxWidth: .infinity).padding(12).background(.gray.opacity(0.1), in: .rect(cornerRadius: 12))
        }
    }
    .padding(16)
}
.frame(height: 300)
```

A `VStack` makes all of its views at once, a `LazyVStack` only those near the screen. Use it for long content, in a `ScrollView`. The rows can have any height.

`.defaultScrollAnchor(.bottom)` starts at the end and stays there, as in a chat. `.scrollPosition($position)` with a `ScrollPosition` lets code scroll to an edge or a view. `.scrollTargetBehavior(.paging)` stops at whole pages.

`.onScrollGeometryChange(for: bool) { |g| g.content_offset.y > 200.0 } action: { |_, far| self.far = far }` says when something about the position changes, such as for a button that leads back to the top.

## Grids

<!-- view: -->
```rust
LazyVGrid(columns: [GridItem(.adaptive(minimum: 100))], spacing: 10) {
    ForEach(0..12) { |i| Color.teal.frame(height: 60).overlay(Text("{i}")) }
}
Grid(alignment: .leading, horizontalSpacing: 16) {
    GridRow { Text("Name"); Text("Crab") }
    GridRow { Text("Legs"); Text("10") }
}
```

A `LazyVGrid` has columns that are `.fixed(100)`, `.flexible()` or, with `.adaptive(minimum: 100)`, as many as fit. A `Grid` makes each column as wide as its widest cell.

## Screens of any size

The size of a window is not the size of a phone: an iPad can show an app beside another one, and a phone can fold. Ask for the size class, not for the device:

```rust
use rustui::prelude::*;

#[view]
pub struct Card {
    #[environment(HorizontalSizeClass)]
    across: UserInterfaceSizeClass,
}
impl View for Card {
    fn body(self) -> impl View {
        let is_wide = *self.across == UserInterfaceSizeClass::Regular;
        // The views keep their state when the layout changes.
        let layout = if is_wide { AnyLayout(HStackLayout().spacing(16)) } else { AnyLayout(VStackLayout().spacing(8)) };
        ui! {
            layout {
                Color.orange.frame(height: 120)
                Text("Beside the picture, or below it")
            }
        }
    }
}
```

- `ViewThatFits { .. }` shows the first of its views that has enough room.
- `GeometryReader { |g| .. }` knows its own size, `g.size`. It takes all the space it is offered, so try the others first. `.onGeometryChange` tells the size of a view without changing it.
- [`NavigationSplitView`](lists.md) has columns on an iPad and pages on a phone.

## The edges of the screen

Content stays clear of the clock, the rounded corners and the keyboard by itself. The colour of a `.background(..)` goes on under them, and any other view does with `.ignoresSafeArea()`:

<!-- view: -->
```rust
Text("Safe").frame(maxWidth: .infinity).background(.orange)
ScrollView { Text("Goes on under the bar") }
    .safeAreaInset(edge: .bottom) { Button("Pay") {}.buttonStyle(.borderedProminent) }
ScrollView(.horizontal) { Text("Starts at the margin, leaves at the edge") }
    .safeAreaPadding(.horizontal, 20)
```

## In front

What is written later is in front. `.zIndex(1)` puts a view in front of the others in its stack, and `.overlay { .. }` puts something in front of one view.

## A layout of your own

Implement `Layout` with two functions: how large it is for a proposal, and where its views go. `#[layout]` lets it take views in braces, with its fields as labels:

```rust
use rustui::prelude::*;

/// Every view a little further to the right than the last.
#[layout]
pub struct Stairs {
    step: f64,
}
impl Layout for Stairs {
    fn size_that_fits(&self, proposal: Proposal, views: &mut LayoutSubviews) -> Size {
        let sizes: Vec<Size> = (0..views.count()).map(|i| views.size_that_fits(i, proposal)).collect();
        let width = sizes.iter().enumerate().map(|(i, s)| s.width + self.step * i as f64).fold(0.0, f64::max);
        Size::new(width, sizes.iter().map(|s| s.height).sum())
    }
    fn place_subviews(&self, bounds: Rect, proposal: Proposal, views: &mut LayoutSubviews) {
        let mut y = bounds.y0;
        for i in 0..views.count() {
            views.place(i, Point::new(bounds.x0 + self.step * i as f64, y), Alignment::TOP_LEADING, proposal);
            y += views.size_that_fits(i, proposal).height;
        }
    }
}
fn steps() -> impl View {
    ui! {
        Stairs(step: 20) { Text("One"); Text("Two"); Text("Three") }
    }
}
```
