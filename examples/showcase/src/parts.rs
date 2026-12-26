//! The standard parts of an app: lists, navigation, presentation, controls,
//! scrolling and layout, with one screen for each group.

use crate::details;
use rustui::prelude::*;
use std::collections::HashSet;
use std::time::Duration;

/// Links to the screens below. Show it inside a `NavigationStack`.
#[view]
pub struct PartsTour {}

impl View for PartsTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Lists") {
                    NavigationLink("Swipe, refresh, edit") { Mailbox() }
                    NavigationLink("Select rows") { Selecting() }
                    NavigationLink("Headers that stay") { Contacts() }
                    NavigationLink("Rows of their own") { RowStyles() }
                    NavigationLink("Space between rows") { details::RowSpacing() }
                    NavigationLink("While it loads") { details::Placeholders() }
                }
                Section("Going places") {
                    NavigationLink("Sheets and covers") { Sheets() }
                    NavigationLink("Menus in menus") { Menus() }
                    NavigationLink("Pages from values") { Destinations() }
                    NavigationLink("Tabs with badges") { Badges() }
                    NavigationLink("Dressed bars") { details::DressedBar() }
                }
                Section("Controls") {
                    NavigationLink("Dates and times") { Dates() }
                    NavigationLink("Pickers") { Pickers() }
                    NavigationLink("Numbers and gauges") { Numbers() }
                    NavigationLink("Boxes and links") { Boxes() }
                    NavigationLink("Styles of your own") { Styles() }
                    NavigationLink("Keys and pointers") { details::Keyboards() }
                }
                Section("Scrolling and layout") {
                    NavigationLink("Scroll to a row") { ScrollTo() }
                    NavigationLink("Starting at the end") { Newest() }
                    NavigationLink("Pages and cards") { Paging() }
                    NavigationLink("Up to the edges") { details::Edges() }
                    NavigationLink("What scrolling tells") { details::Telling() }
                    NavigationLink("One in front") { details::InFront() }
                    NavigationLink("Grids") { Grids() }
                    NavigationLink("A layout of your own") { Layouts() }
                }
            }
            .navigationTitle("Parts")
        }
    }
}

// Lists

#[derive(Clone, PartialEq)]
struct Mail {
    id: u32,
    from: &'static str,
    subject: &'static str,
    unread: bool,
    pinned: bool,
}
impl Identifiable for Mail {
    type Id = u32;
    fn id(&self) -> u32 {
        self.id
    }
}
fn mails() -> Vec<Mail> {
    let all = [
        ("Lan", "Photos from the trip"),
        ("Bank", "Your statement is ready"),
        ("Minh", "Lunch on Friday?"),
        ("Library", "Two books are due"),
        ("Hoa", "The new design"),
        ("Airline", "Check in now"),
    ];
    all.into_iter().zip(1..).map(|((from, subject), id)| Mail { id, from, subject, unread: id % 2 == 1, pinned: false }).collect()
}

#[view]
struct Mailbox {
    #[state(mails())]
    mails: Vec<Mail>,
    #[state(100)]
    next: u32,
}

impl View for Mailbox {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Inbox", footer: "Swipe a row to either side, pull down to refresh, or hold a row to move it.") {
                    ForEach(self.mails.get()) { |mail|
                        let (id, unread) = (mail.id, mail.unread);
                        MailRow(mail)
                            .swipeActions(edge: .leading) {
                                Button(if unread { "Read" } else { "Unread" }, systemImage: "envelope") {
                                    self.mails.update(|m| m.iter_mut().filter(|m| m.id == id).for_each(|m| m.unread = !m.unread))
                                }
                                .tint(.blue)
                            }
                            .swipeActions(edge: .trailing) {
                                Button("Delete", systemImage: "trash", role: .destructive) { self.mails.update(|m| m.retain(|m| m.id != id)) }
                                Button("Pin", systemImage: "pin") {
                                    self.mails.update(|m| m.iter_mut().filter(|m| m.id == id).for_each(|m| m.pinned = !m.pinned))
                                }
                                .tint(.orange)
                            }
                    }
                    .onDelete { |at| self.mails.update(|m| m.remove_at(&at)) }
                    .onMove { |from, to| self.mails.update(|m| m.move_to(&from, to)) }
                }
            }
            .refreshable {
                sleep(Duration::from_millis(1500)).await;
                let id = self.next.get();
                self.next.set(id + 1);
                with_animation(Animation::DEFAULT, || {
                    self.mails.update(|m| m.insert(0, Mail { id, from: "Lan", subject: "One more thing", unread: true, pinned: false }))
                });
            }
            .navigationTitle("Inbox")
            .toolbar { EditButton() }
        }
    }
}

#[view]
struct MailRow {
    mail: Mail,
}

impl View for MailRow {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 12) {
                Circle().fill(if self.mail.unread { .blue } else { .clear }).frame(width: 10, height: 10)
                VStack(alignment: .leading, spacing: 2) {
                    Text(self.mail.from).font(.headline)
                    Text(self.mail.subject).font(.subheadline).foregroundStyle(.secondary)
                }
                Spacer()
                if self.mail.pinned { Image(systemName: "pin.fill").font(.footnote).foregroundStyle(.orange) }
            }
        }
    }
}

const FRUIT: [&str; 6] = ["Apple", "Banana", "Cherry", "Mango", "Orange", "Peach"];

#[view]
struct Selecting {
    #[state(HashSet::from(["Mango"]))]
    many: HashSet<&'static str>,
    #[state(Some("Cherry"))]
    one: Option<&'static str>,
    #[state(false)]
    single: bool,
}

impl View for Selecting {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 0) {
                Picker(selection: $single, options: [(false, "Several"), (true, "One")]).pickerStyle(.segmented).padding(16)
                if self.single.get() {
                    List(selection: $one) {
                        Section("Tap a row", footer: "Selected: {self.one.get().unwrap_or_default()}") {
                            ForEach(FRUIT) { |f| Text(f) }
                        }
                    }
                } else {
                    List(selection: $many) {
                        Section("Tap Edit, then rows", footer: "Selected: {self.many.with(HashSet::len)}") {
                            ForEach(FRUIT) { |f| Text(f) }
                        }
                    }
                }
            }
            .background(.systemGroupedBackground)
            .navigationTitle("Select rows")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { if !self.single.get() { EditButton() } }
        }
    }
}

/// A plain list, whose headers stay at the top.
#[view]
struct Contacts {}

impl View for Contacts {
    fn body(self) -> impl View {
        const NAMES: [(&str, &[&str]); 5] = [
            ("A", &["An", "Anh", "Ân"]),
            ("B", &["Bách", "Bảo", "Bích", "Bình"]),
            ("H", &["Hà", "Hải", "Hoa", "Hùng", "Huy", "Hương"]),
            ("M", &["Mai", "Minh", "My"]),
            ("T", &["Tâm", "Thảo", "Trang", "Trung", "Tú", "Tuấn"]),
        ];
        ui! {
            List {
                for (letter, names) in NAMES {
                    Section {
                        ForEach(names.to_vec()) { |name| Text(name.to_string()) }
                    } header: {
                        HStack {
                            Text(letter.to_string())
                            Spacer()
                            Text("{names.len()} people").font(.footnote)
                        }
                    }
                }
            }
            .listStyle(.plain)
            .navigationTitle("Contacts")
        }
    }
}

#[view]
struct RowStyles {
    #[state(ListStyle::InsetGrouped)]
    style: ListStyle,
}

impl View for RowStyles {
    fn body(self) -> impl View {
        ui! {
            List {
                Section {
                    Picker("List style", selection: $style) {
                        Text("Inset grouped").tag(ListStyle::InsetGrouped)
                        Text("Grouped").tag(ListStyle::Grouped)
                        Text("Plain").tag(ListStyle::Plain)
                    }
                }
                Section {
                    Label("Icons line up", systemImage: "star")
                    Text("On a colour").listRowBackground(.yellow)
                    Text("Without lines").listRowSeparator(.hidden)
                    Text("Moved to the right").listRowInsets(EdgeInsets(top: 0, leading: 60, bottom: 0, trailing: 20))
                    Text("With a badge").badge(3)
                    LabeledContent("Label", value: "Value")
                } header: {
                    HStack {
                        Text("Any view can be a header")
                        Spacer()
                        Button("More") {}
                    }
                } footer: {
                    HStack(spacing: 6) { Image(systemName: "info.circle") Text("And a footer") }
                }
            }
            .listStyle(self.style.get())
            .navigationTitle("Rows")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

// Going places

#[view]
struct Sheets {
    #[state(false)]
    detents: bool,
    #[state(PresentationDetent::Medium)]
    detent: PresentationDetent,
    #[state]
    fruit: Option<&'static str>,
    #[state(false)]
    cover: bool,
    #[state(0)]
    dismissed: i32,
    #[state(false)]
    alert: bool,
}

impl View for Sheets {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Sheets") {
                    Button("Several heights") { self.detents = true }
                    ForEach(["Apple", "Banana"]) { |f| Button("About {f}") { self.fruit.set(Some(f)) } }
                    Button("Full screen") { self.cover = true }
                    Text("Closed {self.dismissed} times").foregroundStyle(.secondary)
                }
                Section("Behind an alert", footer: "Filled controls in the accent colour turn grey. Text and other colours stay.") {
                    Button("Show an alert") { self.alert = true }
                    HStack(spacing: 12) {
                        Button("Accent") {}.buttonStyle(.borderedProminent)
                        Button("Orange") {}.buttonStyle(.borderedProminent).tint(.orange)
                        Slider(value: Binding::constant(0.6), in: 0.0..=1.0) { Text("Level") }
                    }
                    ProgressView(value: 0.6)
                }
            }
            .navigationTitle("Sheets")
            .sheet(isPresented: $detents, onDismiss: { self.dismissed += 1 }) { DetentSheet($detent) }
            .sheet(item: $fruit) { |fruit|
                Text(fruit).font(.largeTitle.bold()).presentationDetents([.height(180)])
            }
            .fullScreenCover(isPresented: $cover, onDismiss: { self.dismissed += 1 }) { CoverPage() }
            .alert("Look behind", isPresented: $alert, message: "The buttons are grey.", buttons: [])
        }
    }
}

#[view]
struct DetentSheet {
    #[binding]
    detent: PresentationDetent,
}

impl View for DetentSheet {
    fn body(self) -> impl View {
        ui! {
            List {
                Section("Drag the list or the grabber") {
                    Button("Medium") { withAnimation { self.detent.set(PresentationDetent::Medium) } }
                    Button("Large") { withAnimation { self.detent.set(PresentationDetent::Large) } }
                    ForEach(1..=20) { |i| Text("Row {i}") }
                }
            }
            .presentationDetents([.height(220), .medium, .large], selection: $detent)
        }
    }
}

#[view]
struct CoverPage {
    #[environment]
    dismiss: Dismiss,
}

impl View for CoverPage {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 20) {
                Image(systemName: "sparkles").font(.system(size: 60)).foregroundStyle(.purple)
                Text("Only a button leads back").font(.title3)
                Button("Close") { self.dismiss.call() }.buttonStyle(.borderedProminent)
            }
        }
    }
}

#[view]
struct Menus {
    #[state(1)]
    sort: i32,
    #[state(true)]
    preview: bool,
    #[state]
    last: Option<LocalizedStringResource>,
}

impl View for Menus {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 30) {
                Menu("Open the menu") {
                    ControlGroup {
                        Choice("Copy", "doc.on.doc", $last)
                        Choice("Share", "square.and.arrow.up", $last)
                        Choice("Delete", "trash", $last)
                    }
                    Menu("Move to") {
                        Choice("Inbox", "tray", $last)
                        Choice("Archive", "archivebox", $last)
                        Menu("More") { Choice("Somewhere else", "folder", $last) }
                    }
                    Picker("Sort by", selection: $sort) {
                        Text("Name").tag(0)
                        Text("Date").tag(1)
                    }
                    Section("View") {
                        Toggle("Show preview", isOn: $preview)
                        Picker("Order in a submenu", selection: $sort) {
                            Text("Name").tag(0)
                            Text("Date").tag(1)
                        }
                        .pickerStyle(.menu)
                    }
                }
                .buttonStyle(.glass)
                if let Some(last) = self.last.get() { Text(last).font(.title3) }
                Spacer()
            }
            .padding(30)
            .navigationTitle("Menus")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Something to choose in the menu above.
#[view]
struct Choice {
    title: &'static str,
    icon: &'static str,
    #[binding]
    last: Option<LocalizedStringResource>,
}

impl View for Choice {
    fn body(self) -> impl View {
        ui! { Button(self.title, systemImage: self.icon) { self.last.set(Some(self.title.into())) } }
    }
}

#[derive(Clone, PartialEq)]
struct Fruit(&'static str);

/// A stack of its own, whose pages are values.
#[view]
struct Destinations {
    #[state(false)]
    open: bool,
}

impl View for Destinations {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 16) {
                Text("The pages of this stack are values in a path, so code can open and close them.")
                    .multilineTextAlignment(.center)
                    .foregroundStyle(.secondary)
                Button("Open the stack") { self.open = true }.buttonStyle(.borderedProminent)
            }
            .padding(30)
            .navigationTitle("Pages from values")
            .navigationBarTitleDisplayMode(.inline)
            .fullScreenCover(isPresented: $open) { PathDemo() }
        }
    }
}

#[view]
struct PathDemo {
    #[state(NavigationPath::new())]
    path: NavigationPath,
    #[environment]
    dismiss: Dismiss,
}

impl View for PathDemo {
    fn body(self) -> impl View {
        ui! {
            NavigationStack(path: $path) {
                List {
                    Section("Links with values") {
                        ForEach(["Apple", "Banana"]) { |f| NavigationLink(f, value: Fruit(f)) }
                        NavigationLink("Number 7", value: 7)
                    }
                    Section("From code") {
                        Button("Three pages at once") {
                            self.path.update(|p| {
                                p.append(Fruit("Cherry"));
                                p.append(1);
                                p.append(2);
                            });
                        }
                    }
                }
                .navigationTitle("A path")
                .toolbar { Button("Done") { self.dismiss.call() } }
                .navigationDestination(for: Fruit) { |fruit| FruitPage(fruit) }
                .navigationDestination(for: i32) { |number| NumberPage(number, $path) }
            }
        }
    }
}

#[view]
struct FruitPage {
    fruit: Fruit,
}

impl View for FruitPage {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 16) {
                Text(self.fruit.0).font(.largeTitle.bold())
                NavigationLink("Number 1", value: 1).buttonStyle(.bordered)
            }
            .navigationTitle(self.fruit.0)
        }
    }
}

#[view]
struct NumberPage {
    number: i32,
    #[binding]
    path: NavigationPath,
}

impl View for NumberPage {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 16) {
                Text("{self.number}").font(.largeTitle.bold())
                Button("Next number") { self.path.update(|p| p.append(self.number + 1)) }
                Button("Back to the start") { self.path.update(|p| p.clear()) }
            }
            .buttonStyle(.bordered)
            .navigationTitle("Number {self.number}")
        }
    }
}

#[view]
struct Badges {
    #[state(false)]
    open: bool,
}

impl View for Badges {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 16) {
                Text("Tap the current tab to go back to the top.").foregroundStyle(.secondary)
                Button("Show tabs") { self.open = true }.buttonStyle(.borderedProminent)
            }
            .padding(30)
            .navigationTitle("Tabs")
            .navigationBarTitleDisplayMode(.inline)
            .fullScreenCover(isPresented: $open) { BadgeTabs() }
        }
    }
}

#[view]
struct BadgeTabs {
    #[environment]
    dismiss: Dismiss,
}

impl View for BadgeTabs {
    fn body(self) -> impl View {
        ui! {
            TabView {
                Tab("Home", systemImage: "house") {
                    NavigationStack {
                        List(1..=60) { |i| NavigationLink("Row {i}") { Text("Page {i}").navigationTitle("Page {i}") } }
                            .navigationTitle("Home")
                            .toolbar { Button("Done") { self.dismiss.call() } }
                    }
                }
                .badge(3)
                Tab("New", systemImage: "star") { ContentUnavailableView("Nothing new", systemImage: "star") }.badge("New")
                Tab("Messages", systemImage: "message") { ContentUnavailableView("No messages", systemImage: "message") }.badge(128)
                Tab("Pages", systemImage: "photo") {
                    TabView {
                        for (i, color) in [Color::INDIGO, Color::TEAL, Color::PINK].into_iter().enumerate() {
                            color.overlay(Text("Page {i + 1}").font(.title.bold()).foregroundStyle(.white))
                        }
                    }
                    .tabViewStyle(.page)
                }
            }
        }
    }
}

// Controls

#[view]
struct Dates {
    #[state(Date(2026, 9, 2).at(9, 30))]
    date: Date,
    #[environment]
    locale: Locale,
}

impl View for Dates {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Compact", footer: self.date.get().formatted_date(&self.locale)) {
                    DatePicker("Date and time", selection: $date)
                    DatePicker("Date", selection: $date, in: Date(2026, 1, 1)..=Date(2026, 12, 31), displayedComponents: .date)
                    DatePicker("Time", selection: $date, displayedComponents: .hourAndMinute)
                }
                Section("Graphical") {
                    DatePicker("Date", selection: $date, displayedComponents: [.date, .hourAndMinute]).datePickerStyle(.graphical)
                }
                Section("Wheel") {
                    DatePicker("Date", selection: $date, displayedComponents: .date).datePickerStyle(.wheel)
                    DatePicker("Date and time", selection: $date).datePickerStyle(.wheel)
                }
            }
            .navigationTitle("Dates")
        }
    }
}

#[view]
struct Pickers {
    #[state(1)]
    size: i32,
    #[state("Mango")]
    fruit: &'static str,
    #[state(Color::ORANGE)]
    color: Color,
}

impl View for Pickers {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("One value, every style") {
                    Picker("Menu", selection: $fruit) { ForEach(FRUIT) { |f| Text(f) } }
                    Picker("Link", selection: $fruit) { ForEach(FRUIT) { |f| Text(f) } }.pickerStyle(.navigationLink)
                    Picker("Wheel", selection: $fruit) { ForEach(FRUIT) { |f| Text(f) } }.pickerStyle(.wheel)
                }
                Section("In the list") {
                    Picker("Size", selection: $size) {
                        Text("Small").tag(0)
                        Text("Medium").tag(1)
                        Text("Large").tag(2)
                    }
                    .pickerStyle(.inline)
                }
                Section("Colour") {
                    ColorPicker("Colour", selection: $color)
                    RoundedRectangle(cornerRadius: 12).fill(self.color.get()).frame(height: 44)
                }
            }
            .navigationTitle("Pickers")
        }
    }
}

#[view]
struct Numbers {
    #[state(0.4)]
    level: f64,
    #[state(4)]
    count: u8,
    #[state(false)]
    editing: bool,
}

impl View for Numbers {
    fn body(self) -> impl View {
        let level = self.level.get();
        ui! {
            Form {
                Section("Sliders and steppers", footer: if self.editing.get() { "Being dragged" } else { "At rest" }) {
                    Slider(value: $level, in: 0.0..=1.0, onEditingChanged: { |on| self.editing = on }) { Text("Level") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("100") }
                    Slider(value: $count, in: 0..=20, step: 2) { Text("Even numbers") }
                    Stepper("Even numbers: {self.count}", value: $count, in: 0..=20, step: 2)
                }
                Section("Gauges") {
                    Gauge(value: level) { Text("Level") } currentValueLabel: { Text("{level * 100.0:.0}%") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("100") }
                    HStack(spacing: 24) {
                        Gauge(value: level) { Text("CPU") } currentValueLabel: { Text("{level * 100.0:.0}") }.gaugeStyle(.accessoryCircular)
                        Gauge(value: level) { Text("CPU") } currentValueLabel: { Text("{level * 100.0:.0}") }.gaugeStyle(.accessoryCircularCapacity).tint(.green)
                        Gauge(value: level) { Text("CPU") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") }.gaugeStyle(.accessoryLinear)
                    }
                    ProgressView("Copying", value: level).currentValueLabel("{level * 100.0:.0}%")
                }
            }
            .navigationTitle("Numbers")
        }
    }
}

#[view]
struct Boxes {
    #[state(LocalizedStringResource("Nothing yet"))]
    last: LocalizedStringResource,
}

impl View for Boxes {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                VStack(spacing: 20) {
                    GroupBox("A box with a title") { Text("And whatever belongs in it.") }
                    ControlGroup {
                        Button("Copy", systemImage: "doc.on.doc") { self.last.set("Copied") }
                        Button("Share", systemImage: "square.and.arrow.up") { self.last.set("Shared") }
                        Button("Delete", systemImage: "trash") { self.last.set("Deleted") }
                    }
                    Text(self.last.get()).foregroundStyle(.secondary)
                    Link("Open a web page", destination: "https://www.rust-lang.org")
                    ShareLink(item: "https://www.rust-lang.org")
                    ContentUnavailableView("No mail", systemImage: "tray", description: "New messages show up here.")
                    ContentUnavailableView::search("rust")
                }
                .padding(20)
            }
            .navigationTitle("Boxes")
        }
    }
}

#[view]
struct Styles {
    #[state(true)]
    on: bool,
    #[state(0.3)]
    value: f64,
}

impl View for Styles {
    fn body(self) -> impl View {
        let checkbox = ToggleStyle::custom(|c| {
            let on = c.is_on.get();
            ui! {
                Button { c.is_on.toggle() } label: {
                    HStack(spacing: 10) {
                        Image(systemName: if on { "checkmark.circle" } else { "circle" }).foregroundStyle(if on { .green } else { .gray })
                        c.label
                    }
                }
                .buttonStyle(.plain)
            }
        });
        let stacked = LabelStyle::custom(|c| ui! { VStack(spacing: 4) { c.icon.font(.title) c.title.font(.caption) } });
        let dots = ProgressViewStyle::custom(|c| {
            let done = (c.fraction_completed.unwrap_or(0.0) * 10.0).round() as i32;
            ui! { HStack(spacing: 6) { for i in 0..10 { Circle().fill(if i < done { .purple } else { .systemFill }).frame(width: 14, height: 14) } } }
        });
        ui! {
            Form {
                Section("Toggles") {
                    Toggle("The usual switch", isOn: $on)
                    Toggle("A button", isOn: $on).toggleStyle(.button).tint(.indigo)
                    Toggle("A checkbox", isOn: $on).toggle_style(checkbox)
                }
                Section("Labels") {
                    HStack(spacing: 30) {
                        Label("Stacked", systemImage: "star.fill").label_style(stacked)
                        Label("Only the title", systemImage: "star.fill").labelStyle(.titleOnly)
                        Label("Only the icon", systemImage: "star.fill").labelStyle(.iconOnly)
                    }
                }
                Section("Progress") {
                    ProgressView(value: self.value.get()).progress_view_style(dots)
                    HStack { ProgressView(value: self.value.get()).progressViewStyle(.circular) Spacer() }
                    Slider(value: $value, in: 0.0..=1.0) { Text("Progress") }
                }
            }
            .navigationTitle("Styles")
        }
    }
}

// Scrolling and layout

#[view]
struct ScrollTo {
    #[state(Some(0))]
    top: Option<i32>,
}

impl View for ScrollTo {
    fn body(self) -> impl View {
        ui! {
            ScrollViewReader { |proxy|
                let (first, middle, last) = (proxy.clone(), proxy.clone(), proxy);
                ScrollView {
                    LazyVStack(spacing: 8) {
                        ForEach(0..500) { |i|
                            Text("Row {i}")
                                .frame(maxWidth: .infinity, height: 44.0 + (i % 4) as f64 * 14.0)
                                .background(RoundedRectangle(cornerRadius: 12).fill(.secondarySystemBackground))
                        }
                    }
                    .padding(.horizontal, 16)
                }
                .scrollPosition(id: $top)
                .safeAreaInset(edge: .bottom) {
                    HStack(spacing: 10) {
                        Button("Top") { withAnimation(.smooth) { first.scroll_to(0, UnitPoint::TOP) } }
                        Button("Row 250") { withAnimation(.smooth) { middle.scroll_to(250, UnitPoint::CENTER) } }
                        Button("End") { withAnimation(.smooth) { last.scroll_to(499, UnitPoint::BOTTOM) } }
                    }
                    .buttonStyle(.glass)
                    .padding(10)
                }
            }
            .navigationTitle("At the top: {self.top.get().unwrap_or(0)}")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Lines that start at the newest one and stay there while more are added.
#[view]
struct Newest {
    #[state((1..=30).collect())]
    lines: Vec<u32>,
    #[state]
    marked: Option<u32>,
    #[state(true)]
    scrolls: bool,
    #[state(true)]
    indicators: bool,
}

impl View for Newest {
    fn body(self) -> impl View {
        ui! {
            VStack(spacing: 0) {
                VStack(spacing: 10) {
                    Toggle("It scrolls", isOn: $scrolls)
                    Toggle("It shows how far", isOn: $indicators)
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                Divider()
                if self.lines.get().is_empty() {
                    ContentUnavailableView {
                        Label("No lines", systemImage: "message")
                    } description: {
                        Text("Lines that you add show up here.")
                    } actions: {
                        Button("Add a line") { self.add() }.buttonStyle(.borderedProminent)
                    }
                } else {
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(self.lines.get(), id: |n| *n) { |n|
                                HStack {
                                    Text("Line {n}")
                                    Spacer()
                                    if self.marked.get() == Some(n) { Image(systemName: "checkmark").foregroundStyle(Color(red: 0.95, green: 0.45, blue: 0.1)) }
                                }
                                .padding(.horizontal, 20)
                                .frame(height: 48)
                                // The room between the two can be tapped as well.
                                .contentShape(Rectangle())
                                .onTapGesture { self.marked = Some(n) }
                                .accessibilityAddTraits(.isButton)
                            }
                        }
                    }
                    .defaultScrollAnchor(.bottom)
                    .scrollDisabled(!self.scrolls.get())
                    .scrollIndicators(if self.indicators.get() { .automatic } else { .hidden })
                }
            }
            .safeAreaInset(edge: .bottom) {
                HStack {
                    Button(role: .destructive) { withAnimation { self.lines.update(|l| l.clear()) } } label: { Text("Remove all").frame(minHeight: 44) }
                    Spacer()
                    Button { self.add() } label: { Text("Add a line").frame(minHeight: 44) }
                }
                .buttonStyle(.borderless)
                .padding(.horizontal, 20)
            }
            .navigationTitle("Starting at the end")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
impl Newest {
    fn add(&self) {
        with_animation(Animation::SMOOTH, || self.lines.update(|l| l.push(l.last().map_or(1, |n| n + 1))));
    }
}

#[view]
struct Paging {}

impl View for Paging {
    fn body(self) -> impl View {
        const COLORS: [Color; 5] = [Color::RED, Color::ORANGE, Color::GREEN, Color::BLUE, Color::PURPLE];
        ui! {
            VStack(alignment: .leading, spacing: 24) {
                Text("One page at a time").font(.headline).padding(.horizontal, 20)
                ScrollView(.horizontal) {
                    LazyHStack(spacing: 0) {
                        ForEach(0..5) { |i|
                            RoundedRectangle(cornerRadius: 20).fill(COLORS[i as usize]).padding(.horizontal, 20)
                                .overlay(Text("Page {i + 1}").font(.title.bold()).foregroundStyle(.white))
                                .containerRelativeFrame(.horizontal)
                                .frame(height: 180)
                        }
                    }
                }
                .scrollTargetBehavior(.paging)
                .frame(height: 200)
                Text("Cards that line up").font(.headline).padding(.horizontal, 20)
                ScrollView(.horizontal) {
                    LazyHStack(spacing: 12) {
                        ForEach(0..12) { |i|
                            RoundedRectangle(cornerRadius: 16).fill(COLORS[i as usize % 5].opacity(0.75))
                                .overlay(Text("{i + 1}").font(.title2.bold()).foregroundStyle(.white))
                                .containerRelativeFrame(.horizontal, count: 5, span: 2, spacing: 12)
                                .frame(height: 120)
                        }
                    }
                    .scrollTargetLayout()
                }
                .scrollTargetBehavior(.viewAligned)
                .contentMargins(.horizontal, 20)
                .frame(height: 140)
                Spacer()
            }
            .padding(.top, 20)
            .navigationTitle("Pages and cards")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct Grids {
    #[state(300.0)]
    width: f64,
}

impl View for Grids {
    fn body(self) -> impl View {
        ui! {
            Form {
                Section("Columns as wide as they need") {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 10) {
                        GridRow {
                            Text("Item")
                            Text("Weight")
                            Text("Price").gridColumnAlignment(.trailing)
                        }
                        .font(.footnote.weight(.semibold))
                        .foregroundStyle(.secondary)
                        Divider()
                        GridRow { Text("Rice") Text("5 kg") Text("4.20") }
                        GridRow { Text("Green tea") Text("250 g") Text("12.00") }
                        GridRow { Text("Everything together").gridCellColumns(2) Text("16.20").bold() }
                    }
                }
                Section("The first that fits", footer: "Make it narrower with the slider.") {
                    ViewThatFits(in: .horizontal) {
                        Label("A long explanation next to an icon", systemImage: "info.circle")
                        Text("A shorter one")
                        Image(systemName: "info.circle")
                    }
                    .frame(width: self.width.get(), height: 40)
                    .background(RoundedRectangle(cornerRadius: 10).fill(.tertiarySystemFill))
                    Slider(value: $width, in: 30.0..=340.0) { Text("Width") }
                }
            }
            .navigationTitle("Grids")
        }
    }
}

/// Puts views in lines, and starts a new one when there is no more room.
#[layout]
struct Flow {
    spacing: f64,
}
impl Flow {
    fn places(&self, width: f64, views: &mut LayoutSubviews) -> (Vec<Point>, Size) {
        let (mut at, mut line, mut widest) = (Point::ZERO, 0.0_f64, 0.0_f64);
        let mut places = Vec::new();
        for i in 0..views.count() {
            let size = views.size_that_fits(i, Proposal::UNSPECIFIED);
            if at.x > 0.0 && at.x + size.width > width {
                at = Point::new(0.0, at.y + line + self.spacing);
                line = 0.0;
            }
            places.push(at);
            at.x += size.width + self.spacing;
            line = line.max(size.height);
            widest = widest.max(at.x - self.spacing);
        }
        (places, Size::new(widest, at.y + line))
    }
}
impl Layout for Flow {
    fn size_that_fits(&self, proposal: Proposal, views: &mut LayoutSubviews) -> Size {
        self.places(proposal.width.unwrap_or(f64::INFINITY), views).1
    }
    fn place_subviews(&self, bounds: Rect, _: Proposal, views: &mut LayoutSubviews) {
        for (i, at) in self.places(bounds.width(), views).0.into_iter().enumerate() {
            views.place(i, bounds.origin() + at.to_vec2(), UnitPoint::TOP_LEADING, Proposal::UNSPECIFIED);
        }
    }
}

struct ColonAlignment;

#[view]
struct Layouts {
    #[state(false)]
    vertical: bool,
}

impl View for Layouts {
    fn body(self) -> impl View {
        const WORDS: [&str; 10] = ["Rust", "views", "flow", "from", "line", "to", "line", "like", "written", "words"];
        let squares = if self.vertical.get() { AnyLayout(VStackLayout().spacing(8)) } else { AnyLayout(HStackLayout().spacing(8)) };
        let colon = HorizontalAlignment::custom::<ColonAlignment>(0.5);
        let line = move |name: &'static str, value: &'static str| {
            ui! {
                HStack(spacing: 4) {
                    Text(name).foregroundStyle(.secondary).fixedSize()
                    Text(value).fixedSize()
                }
                .alignmentGuide(colon) { |d| d.width / 2.0 }
            }
        };
        ui! {
            Form {
                Section("Written in this app") {
                    Flow(spacing: 8) {
                        for word in WORDS {
                            Text(word).padding(.horizontal, 12).padding(.vertical, 6).background(Capsule().fill(.blue.opacity(0.15)))
                        }
                    }
                }
                Section("One layout or another") {
                    squares.content {
                        ForEach(1..=3) { |i|
                            RoundedRectangle(cornerRadius: 10).fill(.teal).frame(width: 60, height: 44).overlay(Text("{i}").foregroundStyle(.white))
                        }
                    }
                    Button("Turn") { withAnimation(.bouncy) { self.vertical.toggle() } }
                }
                Section("Aligned at the middle") {
                    VStack(alignment: colon, spacing: 6) {
                        line("Name", "RustUI")
                        line("Written in", "Rust")
                    }
                }
            }
            .navigationTitle("Layouts")
        }
    }
}
