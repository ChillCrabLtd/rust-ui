//! What the system brings: its own views, pickers, notices and secrets.

use crate::app_resources::*;
use rustui::prelude::*;
use rustui::system::{caches_directory, documents_directory, open_settings};
use rustui_authentication::{LocalAuthentication, authenticate, biometry_type};
use rustui_camera::CameraExt;
use rustui_location::{Location, LocationReading, LocationUpdates, current_location};
use rustui_map::{Map, MapCameraPosition, MapRegion, MapStyle, Marker};
use rustui_video::{AVPlayer, VideoPlayer};
use rustui_web::{WebPage, WebView};
use std::path::PathBuf;

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct SystemTour {}

impl View for SystemTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Views of the system") {
                    NavigationLink("A web page") { Web() }
                    NavigationLink("A map") { Places() }
                    NavigationLink("A film") { Film() }
                    NavigationLink("Between other views") { Mixed() }
                }
                Section("What you have") {
                    NavigationLink("Photos") { Photos() }
                    NavigationLink("Files") { Files() }
                }
                Section("What the app may do") {
                    NavigationLink("Notifications") { Notices() }
                    NavigationLink("Secrets") { Secrets() }
                    NavigationLink("The network") { Network() }
                }
            }
            .navigationTitle("System")
        }
    }
}

/// Runs something that takes a while, from an action.
fn start(work: impl Future<Output = ()> + 'static) {
    rustui::task::Task::new(work);
}

const PAGE: &str = "<meta name=viewport content='width=device-width'><title>Crabs</title>
<style>:root { color-scheme: light dark } body { font: 17px -apple-system; margin: 24px } div { height: 90px; border-radius: 16px; margin: 12px 0 }</style>
<h2>Crabs walk sideways</h2><p>This text is on a web page, which scrolls by itself.</p>
<p><a href='#end'>To the end</a></p><input placeholder='Type here'>
<div style='background: coral'></div><div style='background: orange'></div><div style='background: gold'></div>
<div style='background: teal'></div><div style='background: slateblue'></div><p id=end>The end</p>";

#[view]
struct Web {
    #[state_object]
    page: WebPage,
    #[state(String::new())]
    answer: String,
}

impl View for Web {
    fn body(self) -> impl View {
        let answer = self.answer.get();
        ui! {
            WebView(self.page.clone())
                .ignoresSafeArea(edges: .bottom)
                .overlay(alignment: .top) {
                    if self.page.is_loading.get() {
                        ProgressView(value: self.page.estimated_progress.get())
                    }
                }
                .toolbar {
                    Button("Ask the page", systemImage: "questionmark.circle") {
                        let (page, answer) = (self.page, self.answer);
                        start(async move {
                            answer.set(page.call_javascript("return document.querySelectorAll('div').length").await.unwrap_or_else(|e| e));
                        });
                    }
                    Button("Reload", systemImage: "arrow.clockwise") { self.page.load_html(PAGE, None) }
                }
                .safeAreaInset(edge: .bottom) {
                    if !answer.is_empty() { Text("The page has {answer} boxes").padding(12).glassEffect() }
                }
                .navigationTitle(if self.page.title.get().is_empty() { "Page".into() } else { LocalizedStringResource::from(self.page.title.get()) })
                .navigationBarTitleDisplayMode(.inline)
                .onAppear { self.page.load_html(PAGE, None) }
        }
    }
}

const CITIES: [(&str, Coordinate); 3] =
    [("Hanoi", Coordinate(21.0278, 105.8342)), ("Da Nang", Coordinate(16.0544, 108.2022)), ("Saigon", Coordinate(10.7769, 106.7009))];

#[view]
struct Places {
    #[state(MapCameraPosition::Automatic)]
    position: MapCameraPosition,
    #[state(false)]
    from_above: bool,
    #[state(None)]
    here: Option<Coordinate>,
    #[state(false)]
    following: bool,
    #[state(None)]
    message: Option<LocalizedStringResource>,
}

impl View for Places {
    fn body(self) -> impl View {
        ui! {
            Map(position: $position) {
                ForEach(0..CITIES.len()) { |i| Marker(CITIES[i].0, coordinate: CITIES[i].1).tint(.indigo) }
                if let Some(here) = self.here.get() {
                    Marker("You", coordinate: here).systemImage("figure.wave").tint(.green)
                }
            }
            .mapStyle(if self.from_above.get() { .hybrid } else { .standard })
            .ignoresSafeArea(edges: .bottom)
            .safeAreaInset(edge: .bottom) {
                VStack(spacing: 12) {
                    if let Some(message) = self.message.get() { Text(message).font(.footnote) }
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 12) { self.clone().buttons() }
                        VStack(spacing: 12) { self.clone().buttons() }
                    }
                    Toggle("Seen from above", isOn: $from_above).frame(maxWidth: 260)
                    Toggle("Follow me", isOn: $following).frame(maxWidth: 260)
                    if self.following.get() { Following() }
                }
                .padding(16)
                .glassEffect(in: .rect(cornerRadius: 28))
                .padding(.horizontal, 12)
            }
            .navigationTitle("Map")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

impl Places {
    fn buttons(self) -> impl View {
        ui! {
            Group {
                Button("All") { self.position = MapCameraPosition::Automatic }
                Button("Hanoi") { self.position = MapCameraPosition::Region(MapRegion::around(CITIES[0].1, 4000.0)) }
                Button("Where am I?") {
                    let (here, position, message) = (self.here, self.position, self.message);
                    start(async move {
                        if !Location.request().await.is_allowed() {
                            return message.set(Some("The app may not know that".into()));
                        }
                        match current_location().await {
                            Ok(place) => {
                                let Coordinate { latitude, longitude } = place.coordinate;
                                message.set(Some(format!("You are at {latitude:.4}, {longitude:.4}").into()));
                                here.set(Some(place.coordinate));
                                position.set(MapCameraPosition::Region(MapRegion::around(place.coordinate, 2000.0)));
                            }
                            Err(why) => message.set(Some(why.into())),
                        }
                    });
                }
            }
            .buttonStyle(.bordered)
            .tint(.primary)
        }
    }
}

/// Where the device is, for as long as this is on the screen.
#[view]
struct Following {
    #[state_object]
    updates: LocationUpdates,
}

impl View for Following {
    fn body(self) -> impl View {
        let words = match (self.updates.location.get(), self.updates.error.get()) {
            (_, Some(why)) => why.into(),
            (Some(LocationReading { coordinate: Coordinate { latitude, longitude }, .. }), _) => format!("{latitude:.5}, {longitude:.5}").into(),
            _ => LocalizedStringResource("Looking for you"),
        };
        ui! { Text(words).font(.footnote).monospacedDigit() }
    }
}

/// A film that Apple has online for tests.
const FILM: &str = "https://devstreaming-cdn.apple.com/videos/streaming/examples/bipbop_16x9/bipbop_16x9_variant.m3u8";

#[view]
struct Film {
    #[state_object(AVPlayer(FILM))]
    player: AVPlayer,
}

impl View for Film {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 20) {
                VideoPlayer(player: self.player.clone())
                    .aspectRatio(16.0 / 9.0, contentMode: .fit)
                    .clipShape(RoundedRectangle(cornerRadius: 20))
                HStack(spacing: 24) {
                    Button("Start", systemImage: "backward.fill") { self.player.seek(0.0) }
                    Button(if self.player.is_playing.get() { "Pause" } else { "Play" }) { self.player.toggle() }
                }
                .buttonStyle(.bordered)
                .tint(.primary)
            }
            .padding()
            .navigationTitle("Film")
            .onDisappear { self.player.pause() }
        }
    }
}

/// Several at once, scrolled, clipped, turned and covered.
#[view]
struct Mixed {
    #[state(0)]
    dot: usize,
    #[state(false)]
    turned: bool,
    #[state(false)]
    sheet: bool,
}

impl View for Mixed {
    fn body(self) -> impl View {
        let page = self.dot.get() + 1;
        ui! {
            ScrollView {
                VStack(spacing: 20) {
                    PageControl(count: 5, current: $dot)
                    Text("Page {page} of 5")
                    WebView(url: "https://example.com")
                        .frame(height: 220)
                        .clipShape(RoundedRectangle(cornerRadius: 40))
                        .shadow(radius: 8)
                        .overlay(alignment: .bottomTrailing) {
                            Button("In front") { self.dot = 0usize }.buttonStyle(.borderedProminent).padding(16)
                        }
                        .rotationEffect(.degrees(if self.turned.get() { 8.0 } else { 0.0 }))
                        .opacity(if self.turned.get() { 0.5 } else { 1.0 })
                    HStack(spacing: 12) {
                        Button("Turn it") { withAnimation { self.turned.toggle() } }
                        Button("Cover it") { self.sheet = true }
                    }
                    .buttonStyle(.bordered).tint(.primary)
                    ForEach(0..12) { |i| Text("Line {i}").frame(maxWidth: .infinity).padding().background(.quaternarySystemFill, in: .rect(cornerRadius: 12)) }
                }
                .padding()
            }
            .navigationTitle("Between")
            .sheet(isPresented: $sheet) { Text("In front of everything").presentationDetents([.medium]) }
        }
    }
}

#[view]
struct Photos {
    #[state(None)]
    chosen: Option<PhotosPickerItem>,
    #[state(Vec::new())]
    several: Vec<PhotosPickerItem>,
    #[state(None)]
    photo: Option<Image>,
    #[state(false)]
    taking: bool,
    #[state(None)]
    message: Option<LocalizedStringResource>,
}

impl View for Photos {
    fn body(self) -> impl View {
        let count = self.several.with(Vec::len);
        ui! {
            ScrollView {
                VStack(spacing: 20) {
                    if let Some(photo) = self.photo.get() {
                        photo.resizable().scaledToFit().clipShape(RoundedRectangle(cornerRadius: 20)).accessibilityLabel("Your photo")
                    } else {
                        ContentUnavailableView("No photo yet", systemImage: "photo").frame(height: 220)
                    }
                    if let Some(message) = self.message.get() { Text(message).foregroundStyle(.secondary) }
                    PhotosPicker("Choose a photo", selection: $chosen, matching: .images)
                        .buttonStyle(.borderedProminent)
                    PhotosPicker("Choose up to three", selection: $several, maxSelectionCount: 3).buttonStyle(.bordered).tint(.primary)
                    Text("{count} chosen")
                    Button("Take a photo") { self.taking = true }
                        .cameraCapture(isPresented: $taking) { |photo|
                            match photo {
                                Ok(photo) => self.chosen.set(Some(photo)),
                                Err(why) => self.message.set(Some(why.into())),
                            }
                        }
                        .buttonStyle(.bordered).tint(.primary)
                    if let Some(photo) = self.photo.get() { ShareLink("Share it", item: photo).buttonStyle(.bordered).tint(.primary) }
                }
                .padding()
            }
            .navigationTitle("Photos")
            .onChange(of: self.chosen.get()) { |_, chosen|
                let (photo, message) = (self.photo, self.message);
                start(async move {
                    if let Some(item) = chosen {
                        match item.load_image().await {
                            Ok(image) => {
                                photo.set(Some(image));
                                message.set(None);
                            }
                            Err(why) => message.set(Some(why.into())),
                        }
                    }
                });
            }
        }
    }
}

#[view]
struct Files {
    #[state("Crabs have ten legs.")]
    text: String,
    #[state(false)]
    opening: bool,
    #[state(false)]
    saving: bool,
    #[state(None)]
    looking: Option<PathBuf>,
    #[state(None)]
    message: Option<LocalizedStringResource>,
}

impl View for Files {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("A note", footer: "The file that you open is copied, and the original stays as it is.") {
                    TextEditor(text: $text).frame(height: 110).accessibilityLabel("The note")
                    Button("Open a file") { self.opening = true }
                        .fileImporter(isPresented: $opening, allowedContentTypes: [.plainText, .json]) { |file|
                            match file.and_then(|f| std::fs::read_to_string(f).map_err(|e| e.to_string())) {
                                Ok(text) => self.text.set(text),
                                Err(why) => self.message.set(Some(why.into())),
                            }
                        }
                    Button("Save as a file") { self.saving = true }
                        .fileExporter(isPresented: $saving, item: self.text.get(), contentType: .plainText, defaultFilename: "Note") { |file|
                            self.message = Some(file.map_or_else(|why| why, |f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).into());
                        }
                    Button("Look at it") {
                        let file = documents_directory().join("Note.txt");
                        match std::fs::write(&file, self.text.get()) {
                            Ok(()) => self.looking.set(Some(file)),
                            Err(why) => self.message.set(Some(why.to_string().into())),
                        }
                    }
                    .quickLookPreview($looking)
                }
                Section("Share") {
                    ShareLink("The text", item: self.text.get())
                    ShareLink("A picture", item: Image(.banner))
                }
                if let Some(message) = self.message.get() { Text(message) }
            }
            .navigationTitle("Files")
        }
    }
}

#[view]
struct Notices {
    #[state(String::new())]
    status: String,
    #[state(String::new())]
    answer: String,
    #[state(String::new())]
    link: String,
    #[state(false)]
    in_front: bool,
    #[state(Vec::new())]
    to_come: Vec<String>,
    #[environment]
    locale: Locale,
}

impl View for Notices {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section(footer: "Hold the notification to see its buttons. A tap on it opens a link of this app.") {
                    Button("May the app notify you?") {
                        let status = self.status;
                        start(async move { status.set(format!("{:?}", Notifications.request().await)) });
                    }
                    if !self.status.with(String::is_empty) { LabeledContent("Status", value: self.status.get()) }
                    Toggle("Also while the app is open", isOn: $in_front)
                    Button("Notify me in five seconds") {
                        let (status, locale) = (self.status, self.locale);
                        start(async move {
                            let words = |text: &str| LocalizedStringResource(text).resolve(&locale);
                            let center = UserNotificationCenter::current();
                            center.set_categories([NotificationCategory(
                                "tea",
                                [NotificationAction("later", words("One more minute")), NotificationAction("answer", words("Answer")).text_input(words("How was it?"))],
                            )]);
                            let tea = NotificationContent(words("Your tea is ready")).body(words("It has had four minutes.")).sound().badge(1);
                            let tea = tea.category("tea").url("rustui-showcase://tea").user_info("cup", "blue");
                            if let Err(why) = center.add(NotificationRequest("tea", tea, NotificationTrigger::time_interval(5.0, false))).await {
                                status.set(why);
                            }
                        });
                    }
                    Button("Every morning at nine") {
                        let (status, to_come, locale) = (self.status, self.to_come, self.locale);
                        start(async move {
                            let center = UserNotificationCenter::current();
                            let morning = NotificationContent(LocalizedStringResource("Good morning").resolve(&locale));
                            let nine = DateComponents { hour: Some(9), ..DateComponents::default() };
                            if let Err(why) = center.add(NotificationRequest("morning", morning, NotificationTrigger::date_matching(nine, true))).await {
                                status.set(why);
                            }
                            to_come.set(center.pending_requests().await);
                        });
                    }
                    if !self.to_come.with(Vec::is_empty) { LabeledContent("Still to come", value: self.to_come.get().join(", ")) }
                    Button("Let a server notify you") {
                        let status = self.status;
                        start(async move {
                            let token = UserNotificationCenter::current().register_for_remote_notifications().await;
                            status.set(token.map_or_else(|why| why, |t| t.iter().map(|b| format!("{b:02x}")).collect()));
                        });
                    }
                    Button("Take it back") {
                        UserNotificationCenter::current().remove_all_pending_requests();
                        UserNotificationCenter::current().remove_all_delivered();
                        UserNotificationCenter::current().set_badge_count(0);
                        self.to_come = Vec::new();
                    }
                    Button("Open the settings of this app") { open_settings() }
                }
                Section("What you did with it") {
                    if self.answer.with(String::is_empty) { Text("Nothing yet") } else { Text(self.answer.get()) }
                    if !self.link.with(String::is_empty) { Text(self.link.get()) }
                }
            }
            .navigationTitle("Notifications")
            .onChange(of: self.in_front.get()) { |_, on| UserNotificationCenter::current().set_shows_in_foreground(on) }
            .onOpenURL { |url| self.link = url }
            .onNotificationResponse { |response|
                let button = response.action_identifier.unwrap_or("a tap".into());
                self.answer = format!("{}: {button} {} {:?}", response.identifier, response.user_text.unwrap_or_default(), response.user_info);
            }
        }
    }
}

const KEPT: &str =
    if cfg!(target_os = "android") { "Its key never leaves the hardware of this device." } else { "It is still there when the app is installed again." };

#[view]
struct Secrets {
    #[state(String::new())]
    secret: String,
    #[state(None)]
    message: Option<LocalizedStringResource>,
    #[state(false)]
    open: bool,
}

impl View for Secrets {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("In the keychain", footer: KEPT) {
                    SecureField("A secret", text: $secret)
                    Button("Keep it") { self.message = Some(Keychain::shared().set("secret", &self.secret.get()).map_or_else(Into::into, |()| "Kept".into())) }
                    Button("Read it") {
                        self.message = Some(match Keychain::shared().get("secret") {
                            Ok(Some(secret)) => format!("“{secret}”").into(),
                            Ok(None) => "Nothing there".into(),
                            Err(why) => why.into(),
                        })
                    }
                    Button("Forget it", role: .destructive) { self.message = Some(Keychain::shared().remove("secret").map_or_else(Into::into, |()| "Gone".into())) }
                    if let Some(message) = self.message.get() { Text(message) }
                }
                Section("Is it you?") {
                    LabeledContent("This device has", value: format!("{:?}", biometry_type()))
                    Button(if self.open.get() { "Lock" } else { "Unlock" }, systemImage: if self.open.get() { "checkmark.circle.fill" } else { "lock.fill" }) {
                        let (open, message) = (self.open, self.message);
                        if open.get() { return open.set(false) }
                        start(async move {
                            match authenticate("To show that it knows you", LocalAuthentication::Biometrics).await {
                                Ok(()) => open.set(true),
                                Err(why) => message.set(Some(why.to_string().into())),
                            }
                        });
                    }
                }
            }
            .navigationTitle("Secrets")
        }
    }
}

#[view]
struct Network {
    #[state(String::new())]
    answer: String,
}

impl View for Network {
    fn body(self) -> impl View {
        let network = NetworkMonitor::shared();
        ui! {
            Form {
                Section("Now") {
                    LabeledContent("Online", value: if network.is_connected.get() { "Yes" } else { "No" })
                    LabeledContent("With", value: format!("{:?}", network.interface.get()))
                    LabeledContent("Costs money", value: if network.is_expensive.get() { "Yes" } else { "No" })
                }
                Section("A server") {
                    Button("Ask example.com") {
                        let answer = self.answer;
                        start(async move {
                            let request = UrlRequest("https://example.com").method("HEAD").header("Accept", "text/html");
                            answer.set(match UrlSession::shared().data(request).await {
                                Ok((_, response)) => format!("{} {}", response.status_code, response.header("content-type").unwrap_or_default()),
                                Err(why) => why.to_string(),
                            });
                        });
                    }
                    if !self.answer.with(String::is_empty) { Text(self.answer.get()) }
                }
                Section("Folders") {
                    Text(caches_directory().display().to_string()).font(.footnote)
                }
            }
            .navigationTitle("The network")
        }
    }
}

/// The dots of UIKit, which tell their coordinator when they are tapped, or the
/// stars of Android, which call a closure.
#[view]
struct PageControl {
    count: usize,
    #[binding]
    current: usize,
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl View for PageControl {
    fn body(self) -> impl View {
        ui! { Stepper("Page", value: self.current, in: 0..=self.count - 1) }
    }
}
#[cfg(target_os = "android")]
mod stars {
    use super::PageControl;
    use jni::objects::{JObject, JValue};
    use jni::{jni_sig, jni_str};
    use rustui::android_kit::{AndroidView, AndroidViewRepresentable, Context, MakeView, OnMain, class, implement, number, truth};
    use rustui::prelude::*;

    #[view]
    impl AndroidViewRepresentable for PageControl {
        fn make_android_view(&self, _: &Context<()>) -> MakeView {
            let (count, current) = (self.count as i32, OnMain::new(self.current.clone()));
            Box::new(move |env, activity| {
                let class = class(env, "android.widget.RatingBar")?;
                let stars = env.new_object(&class, jni_sig!("(Landroid/content/Context;)V"), &[JValue::Object(activity)])?;
                env.call_method(&stars, jni_str!("setNumStars"), jni_sig!("(I)V"), &[JValue::Int(count)])?;
                env.call_method(&stars, jni_str!("setStepSize"), jni_sig!("(F)V"), &[JValue::Float(1.0)])?;
                let changed = implement(env, "android.widget.RatingBar$OnRatingBarChangeListener", move |env, _, arguments| {
                    let (rating, by_user) = (number(env, &arguments[1])?, truth(env, &arguments[2])?);
                    if by_user {
                        current.with(move |current| current.set((rating as usize).saturating_sub(1)));
                    }
                    Ok(JObject::null())
                })?;
                let signature = jni_sig!("(Landroid/widget/RatingBar$OnRatingBarChangeListener;)V");
                env.call_method(&stars, jni_str!("setOnRatingBarChangeListener"), signature, &[JValue::Object(&changed)])?;
                Ok(stars)
            })
        }
        fn update_android_view(&self, stars: &AndroidView, _: &Context<()>) {
            let rating = self.current.get() as f32 + 1.0;
            stars.update(move |env, stars| env.call_method(stars, jni_str!("setRating"), jni_sig!("(F)V"), &[JValue::Float(rating)]).map(drop));
        }
        fn size_that_fits(&self, _: Proposal, _: &Context<()>) -> Option<Size> {
            const STAR: f64 = 48.0;
            Some(Size::new(STAR * self.count as f64, 57.0))
        }
    }
}
#[cfg(target_os = "ios")]
mod dots {
    use super::PageControl;
    use objc2::rc::Retained;
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_ui_kit::*;
    use rustui::prelude::*;
    use rustui::ui_kit::{Context, UIViewRepresentable};

    #[view]
    impl UIViewRepresentable for PageControl {
        type UIViewType = UIPageControl;
        type Coordinator = Retained<Target>;
        fn make_coordinator(&self) -> Retained<Target> {
            Target::new(self.current.clone())
        }
        fn make_ui_view(&self, context: &Context<Self::Coordinator>) -> Retained<UIPageControl> {
            let dots = UIPageControl::new(context.main_thread());
            dots.setPageIndicatorTintColor(Some(&UIColor::lightGrayColor()));
            dots.setCurrentPageIndicatorTintColor(Some(&UIColor::orangeColor()));
            // SAFETY: the method exists, and the coordinator lives as long as the view.
            unsafe { dots.addTarget_action_forControlEvents(Some(&**context.coordinator()), sel!(changed:), UIControlEvents::ValueChanged) };
            dots
        }
        fn update_ui_view(&self, dots: &UIPageControl, _: &Context<Self::Coordinator>) {
            dots.setNumberOfPages(self.count as isize);
            dots.setCurrentPage(self.current.get() as isize);
        }
    }

    define_class!(
        #[unsafe(super(objc2::runtime::NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = Binding<usize>]
        pub struct Target;

        impl Target {
            #[unsafe(method(changed:))]
            fn changed(&self, dots: &UIPageControl) {
                self.ivars().set(dots.currentPage() as usize);
            }
        }
    );
    impl Target {
        fn new(current: Binding<usize>) -> Retained<Self> {
            let mtm = MainThreadMarker::new().expect("coordinators are made on the main thread");
            let this = Self::alloc(mtm).set_ivars(current);
            // SAFETY: the initializer of NSObject.
            unsafe { msg_send![super(this), init] }
        }
    }
}
