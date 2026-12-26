//! MapKit's map view.

use crate::{Changed, MapCameraPosition, MapRegion, MapStyle, MapView, Pin};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, Encode, Encoding, MainThreadMarker, MainThreadOnly, Message, class, define_class, extern_class, msg_send};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{UIColor, UIImage, UIResponder, UIView};
use rustui::prelude::*;
use rustui::ui_kit::{Context, UIViewRepresentable};
use std::cell::{Cell, RefCell};

#[link(name = "MapKit", kind = "framework")]
unsafe extern "C" {}
extern_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct MKMapView;
);

/// `CLLocationCoordinate2D`
#[repr(C)]
#[derive(Clone, Copy)]
struct Spot {
    latitude: f64,
    longitude: f64,
}
/// `MKCoordinateSpan`
#[repr(C)]
#[derive(Clone, Copy)]
struct Span {
    latitude: f64,
    longitude: f64,
}
/// `MKCoordinateRegion`
#[repr(C)]
#[derive(Clone, Copy)]
struct Region {
    center: Spot,
    span: Span,
}
// SAFETY: the struct as CoreLocation declares it.
unsafe impl Encode for Spot {
    const ENCODING: Encoding = Encoding::Struct("CLLocationCoordinate2D", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: the struct as MapKit declares it, without a name.
unsafe impl Encode for Span {
    const ENCODING: Encoding = Encoding::Struct("?", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: the struct as MapKit declares it, without a name.
unsafe impl Encode for Region {
    const ENCODING: Encoding = Encoding::Struct("?", &[Spot::ENCODING, Span::ENCODING]);
}
fn spot(c: Coordinate) -> Spot {
    Spot { latitude: c.latitude, longitude: c.longitude }
}

#[view]
impl UIViewRepresentable for MapView {
    type UIViewType = MKMapView;
    type Coordinator = Retained<Delegate>;
    fn make_coordinator(&self) -> Retained<Delegate> {
        let mtm = MainThreadMarker::new().expect("coordinators are made on the main thread");
        let this = Delegate::alloc(mtm).set_ivars(State {
            position: self.position.clone(),
            changed: RefCell::new(self.changed.clone()),
            shown: Cell::new(None),
            style: Cell::new(None),
            pins: RefCell::default(),
        });
        // SAFETY: the initializer of NSObject.
        unsafe { msg_send![super(this), init] }
    }
    fn make_ui_view(&self, context: &Context<Self::Coordinator>) -> Retained<MKMapView> {
        // SAFETY: called on the main thread; the delegate lives as long as the view.
        unsafe {
            let map: Retained<MKMapView> = msg_send![class!(MKMapView), new];
            let _: () = msg_send![&*map, setDelegate: &***context.coordinator()];
            map
        }
    }
    fn update_ui_view(&self, map: &MKMapView, context: &Context<Self::Coordinator>) {
        let state = context.coordinator().ivars();
        state.changed.replace(self.changed.clone());
        if state.style.replace(Some(self.style)) != Some(self.style) {
            // SAFETY: a class with this initializer, and a property of the map.
            unsafe {
                let class = match self.style {
                    MapStyle::Standard => class!(MKStandardMapConfiguration),
                    MapStyle::Imagery => class!(MKImageryMapConfiguration),
                    MapStyle::Hybrid => class!(MKHybridMapConfiguration),
                };
                let style: Retained<AnyObject> = msg_send![class, new];
                let _: () = msg_send![map, setPreferredConfiguration: &*style];
            }
        }
        let new_pins = *state.pins.borrow() != self.pins;
        if new_pins {
            // The map may ask what they look like right away.
            state.pins.replace(self.pins.clone());
            show_pins(map, &self.pins);
        }
        let position = self.position.get();
        let first = state.shown.get().is_none();
        if state.shown.replace(Some(position)) != Some(position) || new_pins && position == MapCameraPosition::Automatic {
            go(map, position, &self.pins, !first);
        }
    }
    fn dismantle_ui_view(map: &MKMapView, _: &Self::Coordinator) {
        // SAFETY: a property that can be null.
        unsafe { msg_send![map, setDelegate: None::<&AnyObject>] }
    }
}

/// Whether there is such a place. MapKit throws an exception for others, and for
/// numbers that are none.
fn exists(c: Coordinate) -> bool {
    c.latitude.abs() <= 90.0 && c.longitude.abs() <= 180.0
}
fn go(map: &MKMapView, position: MapCameraPosition, pins: &[Pin], animated: bool) {
    // SAFETY: methods of the map with the types that MapKit declares, and with places
    // that exist.
    unsafe {
        match position {
            MapCameraPosition::PositionedByUser => {}
            // MapKit's own method for this needs to know the size of the map.
            MapCameraPosition::Automatic => {
                if let Some(all) = MapRegion::of(pins.iter().map(|p| p.coordinate)) {
                    go(map, MapCameraPosition::Region(all), pins, animated);
                }
            }
            MapCameraPosition::Region(r) => {
                let span = Span { latitude: r.latitude_delta.clamp(0.0, 180.0), longitude: r.longitude_delta.clamp(0.0, 360.0) };
                if exists(r.center) && !span.latitude.is_nan() && !span.longitude.is_nan() {
                    let _: () = msg_send![map, setRegion: Region { center: spot(r.center), span }, animated: animated];
                }
            }
            MapCameraPosition::Camera(c) if !exists(c.center_coordinate) => {}
            MapCameraPosition::Camera(c) => {
                let camera: Retained<AnyObject> = msg_send![
                    class!(MKMapCamera),
                    cameraLookingAtCenterCoordinate: spot(c.center_coordinate),
                    fromDistance: c.distance,
                    pitch: c.pitch,
                    heading: c.heading,
                ];
                let _: () = msg_send![map, setCamera: &*camera, animated: animated];
            }
        }
    }
}
fn show_pins(map: &MKMapView, pins: &[Pin]) {
    // SAFETY: as above; the annotations are MKPointAnnotation.
    unsafe {
        let old: Retained<NSArray<AnyObject>> = msg_send![map, annotations];
        let _: () = msg_send![map, removeAnnotations: &*old];
        for pin in pins {
            let new: Retained<AnyObject> = msg_send![class!(MKPointAnnotation), new];
            let _: () = msg_send![&*new, setCoordinate: spot(pin.coordinate)];
            let _: () = msg_send![&*new, setTitle: &*NSString::from_str(&pin.title)];
            let _: () = msg_send![map, addAnnotation: &*new];
        }
    }
}

pub struct State {
    position: Binding<MapCameraPosition>,
    changed: RefCell<Changed>,
    shown: Cell<Option<MapCameraPosition>>,
    style: Cell<Option<MapStyle>>,
    pins: RefCell<Vec<Pin>>,
}
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustUIMapDelegate"]
    #[ivars = State]
    pub struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    // MKMapViewDelegate
    impl Delegate {
        #[unsafe(method_id(mapView:viewForAnnotation:))]
        fn view_for(&self, _: &MKMapView, annotation: &AnyObject) -> Option<Retained<UIView>> {
            self.balloon(annotation)
        }
        #[unsafe(method(mapView:regionDidChangeAnimated:))]
        fn moved(&self, map: &MKMapView, _: bool) {
            let state = self.ivars();
            // SAFETY: a property of the map.
            let r: Region = unsafe { msg_send![map, region] };
            if is_touched(map) && state.shown.get() != Some(MapCameraPosition::PositionedByUser) {
                state.shown.set(Some(MapCameraPosition::PositionedByUser));
                state.position.set(MapCameraPosition::PositionedByUser);
            }
            let changed = state.changed.borrow().0.clone();
            if let Some(changed) = changed {
                let center = Coordinate(r.center.latitude, r.center.longitude);
                changed(MapRegion { center, latitude_delta: r.span.latitude, longitude_delta: r.span.longitude });
            }
        }
    }
);
impl Delegate {
    /// A balloon in the colour of its pin.
    fn balloon(&self, annotation: &AnyObject) -> Option<Retained<UIView>> {
        // SAFETY: MKMarkerAnnotationView and its properties, for an annotation with
        // a title and a place.
        unsafe {
            let title: Option<Retained<NSString>> = msg_send![annotation, title];
            let at: Spot = msg_send![annotation, coordinate];
            let title = title.map(|t| t.to_string()).unwrap_or_default();
            let pins = self.ivars().pins.borrow();
            let same = |p: &&Pin| p.title == title && (p.coordinate.latitude, p.coordinate.longitude) == (at.latitude, at.longitude);
            let known = pins.iter().find(same).cloned();
            let view: *mut AnyObject = msg_send![class!(MKMarkerAnnotationView), alloc];
            let view: *mut UIView = msg_send![view, initWithAnnotation: annotation, reuseIdentifier: None::<&NSString>];
            let view = Retained::from_raw(view)?;
            if let Some([r, g, b, a]) = known.as_ref().and_then(|p| p.tint).map(|t| t.map(f64::from)) {
                let color = UIColor::colorWithRed_green_blue_alpha(r, g, b, a);
                let _: () = msg_send![&*view, setMarkerTintColor: &*color];
            }
            if let Some(name) = known.and_then(|p| p.icon) {
                let image = UIImage::systemImageNamed(&NSString::from_str(&name));
                let _: () = msg_send![&*view, setGlyphImage: image.as_deref()];
            }
            Some(view)
        }
    }
}
/// Whether a finger moves the map, or has just let go of it.
fn is_touched(map: &MKMapView) -> bool {
    // MapKit's gestures are on the view inside.
    let inner = map.subviews().firstObject();
    let busy = |v: Retained<UIView>| {
        // SAFETY: a list of gesture recognizers, and their state: 0 is possible, and
        // 5 failed.
        unsafe {
            let all: Option<Retained<NSArray<AnyObject>>> = msg_send![&*v, gestureRecognizers];
            all.is_some_and(|all| {
                all.iter().any(|g| {
                    let state: isize = msg_send![&*g, state];
                    state != 0 && state != 5
                })
            })
        }
    };
    inner.is_some_and(busy) || busy(map.retain().into_super())
}
