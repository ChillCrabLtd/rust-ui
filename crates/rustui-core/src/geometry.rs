//! Alignment, edges and size proposals.

pub use kurbo::{Affine, BezPath, Insets, Point, Rect, Shape as KurboShape, Size, Vec2};

/// The size a parent offers a child. `None` asks for the child's ideal size,
/// zero for its minimum and infinity for its maximum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proposal {
    /// `None` if the parent leaves it open.
    pub width: Option<f64>,
    /// `None` if the parent leaves it open.
    pub height: Option<f64>,
}
impl Proposal {
    pub const ZERO: Self = Self { width: Some(0.0), height: Some(0.0) };
    pub const INFINITY: Self = Self { width: Some(f64::INFINITY), height: Some(f64::INFINITY) };
    pub const UNSPECIFIED: Self = Self { width: None, height: None };
    /// From a width and a height, each of which can be `None`.
    pub fn new(width: impl Into<Option<f64>>, height: impl Into<Option<f64>>) -> Self {
        Proposal { width: width.into(), height: height.into() }
    }
    /// Exactly this much.
    pub fn exact(size: Size) -> Self {
        Proposal { width: Some(size.width), height: Some(size.height) }
    }
    /// The size of a view that takes everything offered, 10 pt when unspecified.
    pub fn or_default(self) -> Size {
        Size::new(self.width.unwrap_or(10.0), self.height.unwrap_or(10.0))
    }
    pub(crate) fn inset(self, i: Insets) -> Self {
        Proposal { width: self.width.map(|w| (w - i.x_value()).max(0.0)), height: self.height.map(|h| (h - i.y_value()).max(0.0)) }
    }
}

/// A length that a view can have. As in SwiftUI, others are ignored: they are
/// mistakes, and lead to places that are nowhere.
pub(crate) fn length(v: impl Into<f64>) -> Option<f64> {
    Some(v.into()).filter(|v| v.is_finite() && *v >= 0.0)
}
/// Where views in a [`VStack`](struct@crate::views::VStack) line up: a fraction of
/// their width, unless `.alignment_guide(..)` says something else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorizontalAlignment(pub(crate) f64, pub(crate) Option<std::any::TypeId>);
impl HorizontalAlignment {
    pub const LEADING: Self = Self(0.0, None);
    pub const CENTER: Self = Self(0.5, None);
    pub const TRAILING: Self = Self(1.0, None);
    /// An alignment of the app's own, told apart by the type `Id`. Views without
    /// a guide for it line up at `fraction` of their width.
    pub fn custom<Id: 'static>(fraction: f64) -> Self {
        Self(fraction, Some(std::any::TypeId::of::<Id>()))
    }
}

/// Where views in an [`HStack`](crate::views::HStack()) line up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VerticalAlignment {
    Top,
    Center,
    Bottom,
    FirstTextBaseline,
    LastTextBaseline,
}
impl VerticalAlignment {
    pub const TOP: Self = Self::Top;
    pub const CENTER: Self = Self::Center;
    pub const BOTTOM: Self = Self::Bottom;
    pub const FIRST_TEXT_BASELINE: Self = Self::FirstTextBaseline;
    pub const LAST_TEXT_BASELINE: Self = Self::LastTextBaseline;
}

/// A position within a rectangle, as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alignment(pub f64, pub f64);
impl Alignment {
    /// The point on the other side, where the leading edge is on the right.
    pub(crate) fn on_screen(self, rtl: bool) -> Self {
        if rtl { Self(1.0 - self.0, self.1) } else { self }
    }
    pub const TOP_LEADING: Self = Self(0.0, 0.0);
    pub const TOP: Self = Self(0.5, 0.0);
    pub const TOP_TRAILING: Self = Self(1.0, 0.0);
    pub const LEADING: Self = Self(0.0, 0.5);
    pub const CENTER: Self = Self(0.5, 0.5);
    pub const TRAILING: Self = Self(1.0, 0.5);
    pub const BOTTOM_LEADING: Self = Self(0.0, 1.0);
    pub const BOTTOM: Self = Self(0.5, 1.0);
    pub const BOTTOM_TRAILING: Self = Self(1.0, 1.0);

    pub(crate) fn offset(self, container: Size, child: Size) -> Point {
        Point::new((container.width - child.width) * self.0, (container.height - child.height) * self.1)
    }
    pub(crate) fn point(self, size: Size) -> Point {
        Point::new(size.width * self.0, size.height * self.1)
    }
}
impl Default for Alignment {
    fn default() -> Self {
        Self::CENTER
    }
}
/// Gradient end points share the vocabulary of alignment.
pub type UnitPoint = Alignment;

/// A set of edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge(u8);
impl Edge {
    pub const TOP: Self = Self(1);
    pub const LEADING: Self = Self(2);
    pub const BOTTOM: Self = Self(4);
    pub const TRAILING: Self = Self(8);
    pub const HORIZONTAL: Self = Self(10);
    pub const VERTICAL: Self = Self(5);
    pub const ALL: Self = Self(15);
    /// Whether these edges include all of the others.
    pub fn contains(self, other: Edge) -> bool {
        self.0 & other.0 == other.0
    }
    pub(crate) fn insets(self, amount: f64) -> Insets {
        let on = |e| if self.contains(e) { amount } else { 0.0 };
        Insets::new(on(Self::LEADING), on(Self::TOP), on(Self::TRAILING), on(Self::BOTTOM))
    }
}
impl std::ops::BitOr for Edge {
    type Output = Edge;
    fn bitor(self, rhs: Edge) -> Edge {
        Edge(self.0 | rhs.0)
    }
}

/// What `.padding(..)` accepts: nothing, a length, edges, edges and a length,
/// or explicit insets.
pub trait IntoPadding {
    /// The space at each side.
    fn into_insets(self) -> Insets;
}
const DEFAULT_PADDING: f64 = 16.0;
impl IntoPadding for () {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        Insets::uniform(DEFAULT_PADDING)
    }
}
impl IntoPadding for f64 {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        Insets::uniform(self)
    }
}
impl IntoPadding for i32 {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        Insets::uniform(self.into())
    }
}
impl IntoPadding for Edge {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        self.insets(DEFAULT_PADDING)
    }
}
impl<N: Into<f64>> IntoPadding for (Edge, N) {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        self.0.insets(self.1.into())
    }
}
impl IntoPadding for Insets {
    /// The space at each side.
    fn into_insets(self) -> Insets {
        self
    }
}

/// Angles, as `f64` degrees.
pub struct Angle;
impl Angle {
    /// `.degrees(90)` in `ui!`. Angles are in degrees everywhere.
    pub fn degrees(degrees: impl Into<f64>) -> f64 {
        degrees.into()
    }
    /// `.radians(1.57)` in `ui!`, as degrees.
    pub fn radians(radians: impl Into<f64>) -> f64 {
        radians.into().to_degrees()
    }
}
