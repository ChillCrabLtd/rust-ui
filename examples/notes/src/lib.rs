//! Notes that stay on the device: a list with search and swipe actions, and an
//! editor that saves by itself.

mod store;

use rustui::prelude::*;
use rustui::system::application_support_directory;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
pub use store::{Note, Notes};

rustui::app!(App(application_support_directory().join("notes")));
rustui::resources!();

/// The list, with the chosen note beside it or on a page of its own.
#[view]
pub struct App {
    /// Where the notes are kept.
    folder: PathBuf,
    #[state_object(Notes::open(folder))]
    notes: Notes,
    #[state]
    chosen: Option<String>,
}
impl View for App {
    fn body(self) -> impl View {
        let notes = (*self.notes).clone();
        ui! {
            NavigationSplitView {
                NoteList(notes.clone(), $chosen)
            } detail: {
                if let Some(id) = self.chosen.get() {
                    NotePage(notes.clone(), id.clone(), $chosen).id(id)
                } else {
                    ContentUnavailableView("No note selected", systemImage: "doc.text")
                }
            }
            .tint(.ink)
        }
    }
}

#[view]
struct NoteList {
    notes: Notes,
    #[binding]
    chosen: Option<String>,
    #[state]
    query: String,
    /// The ids of the notes at the top.
    #[app_storage("pinned")]
    pinned: Vec<String>,
}
impl View for NoteList {
    fn body(self) -> impl View {
        let (query, pinned) = (self.query.get(), self.pinned.get());
        let all = self.notes.all.get();
        let count = all.len();
        let found = all.into_iter().filter(|n| n.matches(&query));
        let (top, rest): (Vec<Note>, Vec<Note>) = found.partition(|n| pinned.contains(&n.id));
        let nothing = top.is_empty() && rest.is_empty();
        ui! {
            List(selection: $chosen) {
                if !top.is_empty() {
                    Section("Pinned") { self.clone().rows(top, true) }
                }
                if !rest.is_empty() {
                    Section(footer: "{count} notes") { self.clone().rows(rest, false) }
                }
            }
            .overlay {
                if nothing && count > 0 {
                    ContentUnavailableView::search(query)
                } else if nothing {
                    ContentUnavailableView("No notes yet", systemImage: "square.and.pencil", description: "What you write stays on this device.")
                }
            }
            .searchable(text: $query)
            .navigationTitle("Notes")
            .toolbar {
                ToolbarItem(placement: .bottomBar) {
                    Button("New note", systemImage: "square.and.pencil") { self.chosen = Some(self.notes.add()) }
                }
            }
            .alert("The note could not be saved", isPresented: self.notes.has_problem(), message: self.notes.problem.get().unwrap_or_default()) {
                Button("OK") {}
            }
        }
    }
}
impl NoteList {
    fn rows(self, notes: Vec<Note>, pinned: bool) -> impl View {
        ui! {
            ForEach(notes, id: |n| n.id.clone()) { |note|
                NoteRow(note.clone())
                    .swipeActions(edge: .leading) {
                        Button(if pinned { "Unpin" } else { "Pin" }, systemImage: "pin.fill") {
                            withAnimation { self.pin(&note.id, !pinned) }
                        }
                        .tint(.ink)
                    }
                    .swipeActions(edge: .trailing) {
                        Button("Delete", systemImage: "trash", role: .destructive) { self.delete(&note.id) }
                    }
                    .contextMenu {
                        Button(if pinned { "Unpin" } else { "Pin" }, systemImage: "pin") { withAnimation { self.pin(&note.id, !pinned) } }
                        ShareLink("Share", item: note.text.clone())
                        Button("Delete", systemImage: "trash", role: .destructive) { self.delete(&note.id) }
                    }
            }
        }
    }
    fn pin(&self, id: &str, on: bool) {
        self.pinned.update(|all| {
            all.retain(|p| p != id);
            if on {
                all.push(id.into());
            }
        });
    }
    fn delete(&self, id: &str) {
        with_animation(Animation::DEFAULT, || {
            self.pin(id, false);
            self.notes.delete(id);
        });
        if self.chosen.get().as_deref() == Some(id) {
            self.chosen.set(None);
        }
    }
}

#[view]
struct NoteRow {
    note: Note,
}
impl View for NoteRow {
    fn body(self) -> impl View {
        let title = self.note.title().map(str::to_string);
        let preview = self.note.preview().map(str::to_string);
        ui! {
            VStack(alignment: .leading, spacing: 3) {
                match title {
                    Some(title) => Text(title).font(.headline)
                    None => Text("New note").font(.headline)
                }
                HStack(spacing: 6) {
                    Text(when(self.note.edited)).foregroundStyle(.secondary)
                    match preview {
                        Some(preview) => Text(preview).foregroundStyle(.secondary)
                        None => Text("No more text").foregroundStyle(.tertiary)
                    }
                }
                .font(.subheadline)
            }
            .lineLimit(1)
            .padding(.vertical, 2)
        }
    }
}
/// The time today, and the date before that.
fn when(at: SystemTime) -> LocalizedStringResource {
    let today = Date::from(at).is_same_day(&Date::now());
    let style =
        if today { FormatStyle::date_time(DateStyle::Omitted, TimeStyle::Shortened) } else { FormatStyle::date_time(DateStyle::Numeric, TimeStyle::Omitted) };
    LocalizedStringResource::formatted(at, style)
}

#[view]
struct NotePage {
    notes: Notes,
    id: String,
    #[binding]
    chosen: Option<String>,
    #[state(false)]
    deleting: bool,
    #[focus_state]
    writing: bool,
    #[environment]
    phase: ScenePhase,
}
impl View for NotePage {
    fn body(self) -> impl View {
        let text = self.notes.get(&self.id).map(|n| n.text).unwrap_or_default();
        let binding = {
            let (read, write) = (self.clone(), self.clone());
            Binding::new(move || read.notes.get(&read.id).map(|n| n.text).unwrap_or_default(), move |text| write.notes.edit(&write.id, text))
        };
        let words = text.split_whitespace().count();
        ui! {
            TextEditor(text: binding)
                .focused($writing)
                .accessibilityLabel("Note")
                .padding(.horizontal, 12)
                .navigationTitle("")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .principal) { Text("{words} words").font(.footnote).foregroundStyle(.secondary) }
                    ToolbarItem {
                        ShareLink("Share", item: text.clone()).disabled(text.trim().is_empty())
                    }
                    ToolbarItem {
                        Button("Delete", systemImage: "trash") { self.deleting = true }
                    }
                    ToolbarSpacer(.flexible, placement: .keyboard)
                    ToolbarItem(placement: .keyboard) { Button("Done") { self.writing = false } }
                }
                .confirmationDialog("Delete this note?", isPresented: $deleting, titleVisibility: .visible) {
                    Button("Delete", role: .destructive) {
                        self.notes.delete(&self.id);
                        self.chosen = None;
                    }
                }
                // A new note is there to be written.
                .onAppear { if self.is_empty() { self.writing = true } }
                // Saves when typing pauses, and when there may be no other chance.
                .task(id: text) {
                    sleep(Duration::from_millis(500)).await;
                    if !self.is_empty() { self.notes.save(&self.id) }
                }
                .onDisappear { self.notes.save(&self.id) }
                .onChange(of: *self.phase) { |_, _| self.notes.save(&self.id) }
        }
    }
}

impl NotePage {
    fn is_empty(&self) -> bool {
        self.notes.get(&self.id).is_none_or(|n| n.title().is_none())
    }
}

#[preview]
fn empty() -> impl View {
    App(std::env::temp_dir().join("rustui-notes-preview"))
}
