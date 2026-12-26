//! Maps, with the names of MapKit for SwiftUI.
//!
//! ```ignore
//! Map(position: $position) {
//!     Marker("Hoàn Kiếm", coordinate: Coordinate(21.0287, 105.8524)).systemImage("leaf.fill").tint(.green)
//! }
//! .mapStyle(.hybrid)
//! ```

#[cfg(target_os = "ios")]
mod ios;

use rustui::prelude::*;
use rustui::view::Place;
use std::rc::Rc;

/// An area of the map: its middle, and how many degrees it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapRegion {
    /// The middle.
    pub center: Coordinate,
    /// How many degrees it is high.
    pub latitude_delta: f64,
    /// How many degrees it is wide.
    pub longitude_delta: f64,
}
impl MapRegion {
    /// About this many metres around a place.
    pub fn around(center: Coordinate, meters: f64) -> Self {
        const DEGREE: f64 = 111_320.0;
        let across = DEGREE * center.latitude.to_radians().cos().max(0.01);
        MapRegion { center, latitude_delta: 2.0 * meters / DEGREE, longitude_delta: 2.0 * meters / across }
    }
    /// The area with all of these places and some room around them.
    pub fn of(places: impl IntoIterator<Item = Coordinate>) -> Option<Self> {
        let mut places = places.into_iter();
        let first = places.next()?;
        let (mut low, mut high) = (first, first);
        for p in places {
            low = Coordinate(low.latitude.min(p.latitude), low.longitude.min(p.longitude));
            high = Coordinate(high.latitude.max(p.latitude), high.longitude.max(p.longitude));
        }
        let center = Coordinate((low.latitude + high.latitude) / 2.0, (low.longitude + high.longitude) / 2.0);
        let near = Self::around(center, 500.0);
        let wide = |a: f64, b: f64, least: f64| ((b - a) * 1.4).max(least);
        Some(MapRegion {
            center,
            latitude_delta: wide(low.latitude, high.latitude, near.latitude_delta).min(170.0),
            longitude_delta: wide(low.longitude, high.longitude, near.longitude_delta).min(350.0),
        })
    }
}
/// Where to look from: over a place, this many metres away, turned and tilted by
/// so many degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapCamera {
    /// What it looks at.
    pub center_coordinate: Coordinate,
    /// How far away it is, in metres.
    pub distance: f64,
    /// Where it looks, in degrees from north.
    pub heading: f64,
    /// How far it is tilted, in degrees; 0 looks straight down.
    pub pitch: f64,
}

/// What part of the world a map shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MapCameraPosition {
    /// All markers.
    #[default]
    Automatic,
    Region(MapRegion),
    Camera(MapCamera),
    /// The user has moved the map. Set another one to take them back.
    PositionedByUser,
}
impl MapCameraPosition {
    pub const AUTOMATIC: Self = Self::Automatic;
    /// Shows a part of the Earth.
    pub fn region(region: MapRegion) -> Self {
        Self::Region(region)
    }
    /// Looks from a place.
    pub fn camera(camera: MapCamera) -> Self {
        Self::Camera(camera)
    }
}

/// What a map looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapStyle {
    #[default]
    Standard,
    /// Pictures from above.
    Imagery,
    /// Those, with names on them.
    Hybrid,
}
impl MapStyle {
    pub const STANDARD: Self = Self::Standard;
    pub const IMAGERY: Self = Self::Imagery;
    pub const HYBRID: Self = Self::Hybrid;
}

/// What a marker says about itself to the map around it.
#[derive(Clone, Debug, PartialEq)]
struct Pin {
    title: String,
    coordinate: Coordinate,
    icon: Option<String>,
    tint: Option<[f32; 4]>,
}
struct Pins;
impl PreferenceKey for Pins {
    type Value = Vec<Pin>;
    fn default_value() -> Vec<Pin> {
        Vec::new()
    }
    fn reduce(value: &mut Vec<Pin>, next: Vec<Pin>) {
        value.extend(next);
    }
}

/// A balloon on a [`struct@Map`].
#[derive(Clone)]
pub struct Marker {
    title: LocalizedStringResource,
    coordinate: Coordinate,
    icon: Option<String>,
    tint: Option<Color>,
}
/// In `ui!`: `Marker("Hanoi", coordinate: Coordinate(21.03, 105.83)).tint(.red)`.
#[allow(non_snake_case)]
pub fn Marker(title: impl Into<LocalizedStringResource>, coordinate: Coordinate) -> Marker {
    Marker { title: title.into(), coordinate, icon: None, tint: None }
}
#[doc(hidden)]
pub struct MarkerLabels {
    pub title: Place<0>,
    pub coordinate: Place<1>,
}
impl rustui::view::Labelled for Marker {
    type Labels = MarkerLabels;
}
impl Marker {
    /// A symbol in the balloon, by its name in SF Symbols: the map is the
    /// system's, and so are its pictures.
    pub fn system_image(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }
    /// Its colour, instead of red.
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
}
impl rustui::view::Dynamic for Marker {}
impl View for Marker {
    fn body(self) -> impl View {
        Spot(self.title, self.coordinate, self.icon, self.tint)
    }
}
/// Tells the map in the language and the colours of where the marker is.
#[view]
struct Spot {
    title: LocalizedStringResource,
    coordinate: Coordinate,
    icon: Option<String>,
    tint: Option<Color>,
    #[environment]
    locale: Locale,
    #[environment]
    scheme: ColorScheme,
}
impl View for Spot {
    fn body(self) -> impl View {
        let tint = self.tint.map(|t| t.resolve(*self.scheme));
        let pin = Pin { title: self.title.resolve(&self.locale), coordinate: self.coordinate, icon: self.icon, tint };
        Color::CLEAR.frame(Frame::new().width(0.0).height(0.0)).preference(Pins, vec![pin])
    }
}

/// A map of the world with markers on it, which people can move, turn and tilt.
#[derive(Clone)]
pub struct Map<C> {
    position: Binding<MapCameraPosition>,
    content: C,
    style: MapStyle,
    changed: Option<Rc<dyn Fn(MapRegion)>>,
}
/// In `ui!`: `Map(position: $position) { Marker(..) }`.
#[allow(non_snake_case)]
pub fn Map<C: View>(position: impl Into<Binding<MapCameraPosition>>, content: C) -> Map<C> {
    Map { position: position.into(), content, style: MapStyle::default(), changed: None }
}
#[doc(hidden)]
pub struct MapLabels {
    pub position: Place<0>,
}
impl<C> rustui::view::Labelled for Map<C> {
    type Labels = MapLabels;
}
impl<C> Map<C> {
    /// Streets, pictures from above, or both.
    pub fn map_style(mut self, style: MapStyle) -> Self {
        self.style = style;
        self
    }
    /// Says what the map shows each time it has come to rest:
    /// `.onMapCameraChange { |region| .. }`.
    pub fn on_map_camera_change(mut self, action: impl Fn(MapRegion) + 'static) -> Self {
        self.changed = Some(Rc::new(action));
        self
    }
}
impl<C> rustui::view::Dynamic for Map<C> {}
impl<C: View> View for Map<C> {
    fn body(self) -> impl View {
        Marked(self.position, self.style, Changed(self.changed), AnyView::new(self.content))
    }
}
/// What to call, if anything.
#[derive(Clone)]
struct Changed(#[cfg_attr(not(target_os = "ios"), allow(dead_code))] Option<Rc<dyn Fn(MapRegion)>>);

/// Collects the markers.
#[view]
struct Marked {
    #[binding]
    position: MapCameraPosition,
    style: MapStyle,
    changed: Changed,
    content: AnyView,
    #[state(Vec::new())]
    pins: Vec<Pin>,
}
impl View for Marked {
    fn body(self) -> impl View {
        let pins = self.pins;
        // In one view, or each marker would be told about on its own.
        let content = ZStack(self.content).on_preference_change(Pins, move |new| pins.set(new));
        MapView(self.position, self.style, self.changed, self.pins.get()).background(content)
    }
}

#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
#[view]
struct MapView {
    #[binding]
    position: MapCameraPosition,
    style: MapStyle,
    changed: Changed,
    pins: Vec<Pin>,
}
#[cfg(not(target_os = "ios"))]
#[view]
impl UIViewRepresentable for MapView {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_has_room_for_all_places() {
        assert_eq!(MapRegion::of([]), None);
        let one = MapRegion::of([Coordinate(21.0, 105.0)]).unwrap();
        assert_eq!(one, MapRegion::around(Coordinate(21.0, 105.0), 500.0));
        let two = MapRegion::of([Coordinate(21.0, 105.0), Coordinate(11.0, 107.0)]).unwrap();
        assert_eq!(two.center, Coordinate(16.0, 106.0));
        assert!(two.latitude_delta > 10.0 && two.longitude_delta > 2.0);
        // Degrees are narrower far from the equator.
        let north = MapRegion::around(Coordinate(60.0, 10.0), 1000.0);
        assert!((north.longitude_delta / north.latitude_delta - 2.0).abs() < 1e-6);
    }
}
