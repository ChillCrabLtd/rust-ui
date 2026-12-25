//! Everything that wears Liquid Glass, one page for each kind.

use crate::Backdrop;
use rustui::prelude::*;

/// The list of pages.
#[view]
pub struct GlassTour {}

impl View for GlassTour {
    fn body(self) -> impl View {
        ui! {
            List {
                Section(footer: "Hold and drag along the tab bar to see its lens. Scroll any page down to fold it.") {
                    NavigationLink("Kinds of glass") { GlassScreen() }
                    NavigationLink("Glass that flows") { FlowScreen() }
                }
                Section("Panes that open") {
                    NavigationLink("Menus and popovers") { MenusScreen() }
                }
                Section("Bars") {
                    NavigationLink("Toolbars") { ToolbarScreen() }
                    NavigationLink("Search") { SearchScreen() }
                }
                Section("Controls with a lens") {
                    LensControls()
                }
            }
            .navigationTitle("Liquid Glass")
        }
    }
}

#[view]
struct GlassScreen {
    #[state(false)]
    apart: bool,
}

impl View for GlassScreen {
    fn body(self) -> impl View {
        let gap = if self.apart.get() { 72.0 } else { 8.0 };
        ui! {
            ZStack {
                Backdrop()
                VStack(spacing: 22) {
                    Text("Regular glass").font(.title2).padding().glassEffect(.regular.interactive())
                    Text("Clear glass").font(.title2).padding().glassEffect(.clear.interactive())
                    Text("Tinted glass").font(.title2).padding().glassEffect(.regular.tint(.blue).interactive())
                    Text("A card of glass").font(.title2).frame(width: 300, height: 120).glassEffect(.regular, in: .rect(cornerRadius: 28))
                    GlassEffectContainer(spacing: 40) {
                        HStack(spacing: gap) {
                            Image(systemName: "pencil").frame(width: 64, height: 64).glassEffect()
                            Image(systemName: "trash").frame(width: 64, height: 64).glassEffect()
                        }
                    }
                    .onTapGesture { withAnimation(.bouncy) { self.apart.toggle() } }
                    HStack {
                        Button("Glass") {}.buttonStyle(.glass)
                        Button("Prominent") {}.buttonStyle(.glassProminent)
                    }
                    HStack {
                        Button("Bordered") {}.buttonStyle(.bordered)
                        Button("Bordered P") {}.buttonStyle(.borderedProminent)
                    }
                    HStack {
                        Button("Large") {}.buttonStyle(.glass).controlSize(.large)
                        Button("Small") {}.buttonStyle(.glass).controlSize(.small)
                    }
                }
            }
            .navigationTitle("Kinds of glass")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// Buttons that come out of one another.
#[view]
struct FlowScreen {
    #[state(false)]
    open: bool,
}

impl View for FlowScreen {
    fn body(self) -> impl View {
        ui! {
            ZStack {
                Backdrop()
                VStack(spacing: 30) {
                    GlassEffectContainer(spacing: 30) {
                        HStack(spacing: 16) {
                            Button(role: .cancel) { withAnimation(.bouncy) { self.open.toggle() } } label: {
                                Image(systemName: if self.open.get() { "xmark" } else { "plus" }).font(.title2).frame(width: 60, height: 60).glassEffect()
                            }
                            .buttonStyle(.plain)
                            if self.open.get() {
                                Image(systemName: "photo").font(.title2).frame(width: 60, height: 60).glassEffect().transition(.opacity)
                                Image(systemName: "pencil").font(.title2).frame(width: 60, height: 60).glassEffect().transition(.opacity)
                            }
                        }
                    }
                    Text("Tap the button").font(.headline).padding().glassEffect()
                }
            }
            .navigationTitle("Glass that flows")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct MenusScreen {
    #[state("Nothing chosen yet")]
    chosen: &'static str,
    #[state(false)]
    dialog: bool,
    #[state(false)]
    popover: bool,
    #[state(false)]
    alert: bool,
}

impl View for MenusScreen {
    fn body(self) -> impl View {
        ui! {
            ZStack {
                Backdrop()
                VStack(spacing: 44) {
                    Text(LocalizedStringResource::from(self.chosen.get())).font(.headline).padding().glassEffect()
                    Menu("Menu") {
                        Button("Copy", systemImage: "doc.on.doc") { self.chosen = "Copied" }
                        Button("Share", systemImage: "square.and.arrow.up") { self.chosen = "Shared" }
                        Divider()
                        Button("Delete", systemImage: "trash", role: .destructive) { self.dialog = true }
                    }
                    .buttonStyle(.glass)
                    Button("Confirmation dialog") { self.dialog = true }
                        .buttonStyle(.glass)
                        .confirmationDialog("Delete this?", isPresented: $dialog, titleVisibility: .visible) {
                            Button("Delete", role: .destructive) { self.chosen = "Deleted" }
                            Button("Archive") { self.chosen = "Archived" }
                        } message: {
                            Text("You cannot undo this.")
                        }
                    Button("Popover") { self.popover = true }
                        .buttonStyle(.glass)
                        .popover(isPresented: $popover) { Text("Any view fits in here").padding(24) }
                    Text("Hold me")
                        .foregroundStyle(.black)
                        .padding()
                        .background(.yellow, in: .rect(cornerRadius: 16))
                        .contextMenu {
                            Button("Copy", systemImage: "doc.on.doc") { self.chosen = "Copied" }
                            Button("Delete", systemImage: "trash", role: .destructive) { self.chosen = "Deleted" }
                        }
                    Button("Alert") { self.alert = true }
                        .buttonStyle(.glassProminent)
                        .alert("Leave without saving?", isPresented: $alert) {
                            Button("Stay", role: .cancel) {}
                            Button("Leave") { self.chosen = "Left" }
                        } message: {
                            Text("Your changes will be lost.")
                        }
                }
            }
            .navigationTitle("Menus and popovers")
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}

#[view]
struct ToolbarScreen {
    #[state(0)]
    added: i32,
}

impl View for ToolbarScreen {
    fn body(self) -> impl View {
        ui! {
            List {
                Text("Added: {self.added}")
                Text("Items side by side share a piece of glass. A spacer splits it.").foregroundStyle(.secondary)
                ForEach(1..=30) { |i| Text("Row {i}") }
            }
            .navigationTitle("Toolbars")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem { Button("Add", systemImage: "plus") { self.added += 1 } }
                ToolbarItem { Button("Share", systemImage: "square.and.arrow.up") {} }
                ToolbarSpacer(.fixed)
                ToolbarItem { Button("Done", systemImage: "checkmark") { self.added = 0 }.buttonStyle(.glassProminent) }
                ToolbarItem(placement: .bottomBar) { Button("Folder", systemImage: "folder") {} }
                ToolbarItem(placement: .bottomBar) { Button("Bookmark", systemImage: "bookmark") {} }
                ToolbarSpacer(.flexible, placement: .bottomBar)
                ToolbarItem(placement: .bottomBar) { Button("New", systemImage: "square.and.pencil") { self.added += 1 } }
            }
        }
    }
}

/// Finds icons by name. Also the search tab.
#[view]
pub struct SearchScreen {
    #[state]
    text: String,
}

impl View for SearchScreen {
    fn body(self) -> impl View {
        let wanted = self.text.get().to_lowercase();
        let found: Vec<&'static str> = ICON_NAMES.iter().copied().filter(|n| n.contains(&wanted)).collect();
        ui! {
            List {
                if found.is_empty() {
                    Text("No icon is called “{self.text}”.").foregroundStyle(.secondary)
                }
                ForEach(found) { |name|
                    HStack(spacing: 14) {
                        Image(systemName: name).foregroundStyle(.blue).frame(width: 28)
                        Text(name)
                    }
                }
            }
            .navigationTitle("Icons")
            .searchable(text: $text, prompt: "Find an icon")
        }
    }
}

#[view]
struct LensControls {
    #[state(true)]
    on: bool,
    #[state(0.5)]
    value: f64,
    #[state(1)]
    part: i32,
}

impl View for LensControls {
    fn body(self) -> impl View {
        ui! {
            Toggle("Hold the knob", isOn: $on)
            Slider(value: $value, in: 0.0..=1.0).accessibilityLabel("Value")
            Picker(selection: $part, options: [(0, "Day"), (1, "Week"), (2, "Month")]).pickerStyle(.segmented)
        }
    }
}
