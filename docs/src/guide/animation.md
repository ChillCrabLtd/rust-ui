# Animation and gestures

## Animate a change

Change a state inside `withAnimation`, and everything that depends on it moves to its new place, size and colour:

<!-- view: #[state(false)] large: bool -->
```rust
Circle()
    .fill(if self.large.get() { .orange } else { .teal })
    .frame(width: if self.large.get() { 160 } else { 80 }, height: 80)
Button("Change") { withAnimation(.bouncy) { self.large.toggle() } }
```

- `.smooth`, `.snappy` and `.bouncy` are springs. Springs keep their speed when they are interrupted, so you can tap twice. `.easeInOut(duration: 0.3)` and `.linear(duration: 1)` are curves.
- `.animation(.snappy, value: x)` animates the view whenever `x` changes, whoever changed it.
- `$is_on.animation(.snappy)` is a binding that animates what it changes.

## Views that come and go

<!-- view: #[state(true)] shown: bool -->
```rust
if self.shown.get() {
    Text("Saved").padding(12).background(.green, in: .capsule).transition(.move(edge: .top).combined(with: .opacity))
}
Button("Toggle") { withAnimation { self.shown.toggle() } }
```

Without a `.transition` a view fades. It only shows if the change is animated.

## From one place to another

`.matchedGeometryEffect(id: .., in: self.space)` on two views lets one fly to the place of the other. A page can grow out of the view that opened it:

```rust
use rustui::prelude::*;

#[view]
pub struct Album {
    #[namespace]
    space: Namespace,
}
impl View for Album {
    fn body(self) -> impl View {
        ui! {
            NavigationStack {
                ForEach(0..3) { |i|
                    NavigationLink {
                        Color.orange.navigationTransition(.zoom(sourceID: i, in: self.space))
                    } label: {
                        Color.orange.frame(width: 80, height: 80).matchedTransitionSource(id: i, in: self.space)
                    }
                }
            }
        }
    }
}
```

## Something that never ends

<!-- view: -->
```rust
PhaseAnimator([1.0, 1.2]) { |size|
    Image(systemName: "heart.fill").foregroundStyle(.pink).scaleEffect(size)
} animation: { |_| .easeInOut(duration: 0.6) }
TimelineView(.animation) { |now|
    Circle().frame(width: 8, height: 8).offset(y: (now.time * 4.0).sin() * 6.0)
}
```

An app that shows nothing that moves uses no power, so stop what nobody looks at.

## Gestures

```rust
use rustui::prelude::*;

#[view]
pub struct Ball {
    #[state(Vec2::ZERO)]
    at: Vec2,
    /// Goes back to zero when the finger lifts.
    #[gesture_state(Vec2::ZERO)]
    pull: Vec2,
}
impl View for Ball {
    fn body(self) -> impl View {
        ui! {
            Circle()
                .fill(.orange)
                .frame(width: 80, height: 80)
                .offset(x: self.at.get().x + self.pull.get().x, y: self.at.get().y + self.pull.get().y)
                .gesture(
                    DragGesture()
                        .updating($pull) { |drag, pull, _| *pull = drag.translation }
                        .onEnded { |drag| self.at += drag.translation }
                )
                .onTapGesture(count: 2) { withAnimation(.bouncy) { self.at = Vec2::ZERO } }
        }
    }
}
```

- There are `TapGesture`, `LongPressGesture`, `DragGesture`, `MagnifyGesture` and `RotateGesture`, which combine with `.simultaneously(with:)`, `.sequenced(before:)` and `.exclusively(before:)`.
- The innermost view that recognises something wins. `.highPriorityGesture` and `.simultaneousGesture` change that.
- `.visualEffect { |view, geometry| .. }` moves, scales and fades a view without running any `body`, for things that follow a finger or a scroll position.
- `.draggable(value)` and `.dropDestination(for: String) { .. }` are for dragging things from one view to another.
- `.sensoryFeedback(.success, trigger: x)` lets the user feel it.

When the user has asked for less motion, the system's own animations become fades. Look at `#[environment(AccessibilityReduceMotion)]` for yours.
