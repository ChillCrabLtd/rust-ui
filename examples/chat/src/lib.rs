//! Conversations: a long list that starts at its end, bubbles, a field above the
//! keyboard, and friends who answer.

mod model;

pub use model::{Chat, Chats, Message};
use rustui::prelude::*;

rustui::app!(App());
rustui::resources!();

/// The conversations, with one of them beside the list or on a page of its own.
#[view]
pub struct App {
    #[state_object(Chats::new(&Locale::current()))]
    chats: Chats,
    #[state]
    chosen: Option<usize>,
}
impl View for App {
    fn body(self) -> impl View {
        ui! {
            NavigationSplitView {
                List(selection: $chosen) {
                    ForEach(self.chats.all.get(), id: |c| c.id) { |chat| ChatRow(chat) }
                }
                .navigationTitle("Chats")
            } detail: {
                if let Some(chat) = self.chosen.get().and_then(|i| self.chats.all.get().get(i).cloned()) {
                    ChatPage(chat.clone()).id(chat.id)
                } else {
                    ContentUnavailableView("No chat selected", systemImage: "message")
                }
            }
            .tint(.grape)
        }
    }
}

#[view]
struct Face {
    chat: Chat,
    size: f64,
}
impl View for Face {
    fn body(self) -> impl View {
        ui! {
            Circle()
                .fill(self.chat.color.opacity(0.22))
                .frame(width: self.size, height: self.size)
                .overlay(Text(self.chat.emoji).font(.system(size: self.size * 0.56)))
                .accessibilityHidden(true)
        }
    }
}

#[view]
struct ChatRow {
    chat: Chat,
}
impl View for ChatRow {
    fn body(self) -> impl View {
        let is_new = self.chat.unread.get() > 0;
        ui! {
            HStack(spacing: 12) {
                Face(self.chat.clone(), 52)
                VStack(alignment: .leading, spacing: 3) {
                    HStack {
                        Text(self.chat.name).font(.headline)
                        Spacer()
                        if let Some(last) = self.chat.last() {
                            Text(when(last.at)).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                    if self.chat.is_typing.get() {
                        Text("is writing…").foregroundStyle(.grape)
                    } else if let Some(last) = self.chat.last() {
                        Text(last.text)
                            .fontWeight(if is_new { .semibold } else { .regular })
                            .foregroundStyle(if is_new { .primary } else { .secondary })
                    }
                }
                .lineLimit(1)
            }
            .padding(.vertical, 4)
            .badge(self.chat.unread.get())
        }
    }
}
/// The time today, and the date before that.
fn when(at: Date) -> LocalizedStringResource {
    let is_today = at.is_same_day(&Date::now());
    LocalizedStringResource::formatted(at, if is_today { FormatStyle::date_time(DateStyle::Omitted, TimeStyle::Shortened) } else { DAY })
}
const DAY: FormatStyle = FormatStyle::date_time(DateStyle::Abbreviated, TimeStyle::Omitted);

#[view]
struct ChatPage {
    chat: Chat,
    #[state(ScrollPosition::default())]
    position: ScrollPosition,
}
impl View for ChatPage {
    fn body(self) -> impl View {
        ui! {
            Messages(self.chat.clone())
                .defaultScrollAnchor(.bottom)
                .scrollPosition($position)
                .scrollDismissesKeyboard(.interactively)
                .safeAreaInset(edge: .bottom, spacing: 0) {
                    Composer { |text|
                        self.chat.send(text);
                        // Wherever the reader was.
                        self.position.update(|p| p.scroll_to_edge(Edge::BOTTOM));
                    }
                }
                .navigationTitle(self.chat.name)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .principal) {
                        HStack(spacing: 8) {
                            Face(self.chat.clone(), 30)
                            Text(self.chat.name).font(.headline)
                        }
                    }
                }
                .onAppear { self.chat.is_open = true; self.chat.unread = 0usize }
                .onDisappear { self.chat.is_open = false }
        }
    }
}

/// A row of the conversation.
#[derive(Clone, PartialEq)]
enum Row {
    Day(Date),
    /// With whether it is the last of several from the same person.
    Bubble(Message, bool),
}
impl Identifiable for Row {
    type Id = (bool, i64);
    fn id(&self) -> (bool, i64) {
        match self {
            Row::Day(d) => (true, i64::from(d.year()) * 10_000 + i64::from(d.month()) * 100 + i64::from(d.day())),
            Row::Bubble(m, _) => (false, m.id as i64),
        }
    }
}
fn rows(messages: &[Message]) -> Vec<Row> {
    let mut rows = Vec::with_capacity(messages.len() + messages.len() / 8);
    for (i, m) in messages.iter().enumerate() {
        if i == 0 || !messages[i - 1].at.is_same_day(&m.at) {
            rows.push(Row::Day(m.at));
        }
        let next = messages.get(i + 1).filter(|n| n.is_mine == m.is_mine && n.at.is_same_day(&m.at));
        rows.push(Row::Bubble(m.clone(), next.is_none()));
    }
    rows
}

#[view]
struct Messages {
    chat: Chat,
}
impl View for Messages {
    fn body(self) -> impl View {
        ui! {
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(self.chat.messages.with(|m| rows(m))) { |row|
                        match row {
                            Row::Day(day) => Text(day, format: DAY).font(.footnote.weight(.semibold)).foregroundStyle(.secondary).padding(.vertical, 14)
                            Row::Bubble(message, is_last) => Bubble(self.chat.clone(), message, is_last)
                        }
                    }
                }
                .padding(.horizontal, 12)
                if self.chat.is_typing.get() {
                    HStack { Dots(self.chat.color); Spacer() }.padding(.horizontal, 12).transition(.opacity)
                }
            }
            .contentMargins(.bottom, 8)
        }
    }
}

/// The corner that points at who said it.
fn shape(is_mine: bool, points: bool) -> UnevenRoundedRectangle {
    let corner = |pointed: bool| if pointed { 6.0 } else { 20.0 };
    UnevenRoundedRectangle()
        .top_leading_radius(20.0)
        .bottom_leading_radius(corner(points && !is_mine))
        .bottom_trailing_radius(corner(points && is_mine))
        .top_trailing_radius(20.0)
}

#[view]
struct Bubble {
    chat: Chat,
    message: Message,
    is_last: bool,
}
impl View for Bubble {
    fn body(self) -> impl View {
        let is_mine = self.message.is_mine;
        ui! {
            HStack {
                if is_mine { Spacer(minLength: 56) }
                Text(self.message.text.clone())
                    .foregroundStyle(if is_mine { .white } else { .primary })
                    .padding(.horizontal, 14)
                    .padding(.vertical, 9)
                    .background { shape(is_mine, self.is_last).fill(if is_mine { .violet } else { .tertiarySystemFill }) }
                    .overlay(alignment: if is_mine { .topLeading } else { .topTrailing }) {
                        if self.message.is_liked {
                            Text("❤️").font(.caption).padding(4).background(.background, in: .capsule).offset(x: if is_mine { -10 } else { 10 }, y: -10).transition(.scale)
                        }
                    }
                    .onTapGesture(count: 2) { withAnimation(.bouncy) { self.chat.like(self.message.id) } }
                    .accessibilityAction(named: "Like") { self.chat.like(self.message.id) }
                if !is_mine { Spacer(minLength: 56) }
            }
            .padding(.bottom, if self.is_last { 10 } else { 2 })
        }
    }
}

/// Three dots that rise one after the other while somebody writes.
#[view]
struct Dots {
    color: Color,
}
impl View for Dots {
    fn body(self) -> impl View {
        ui! {
            TimelineView(.animation) { |now|
                HStack(spacing: 5) {
                    ForEach(0..3) { |i|
                        let wave = (now.time * 6.0 - i as f64 * 0.7).sin().max(0.0);
                        Circle().fill(self.color).frame(width: 8, height: 8).offset(y: wave * -4.0)
                    }
                }
            }
            .padding(14)
            .background(.tertiarySystemFill, in: .capsule)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("is writing…")
        }
    }
}

/// The field that grows with its text, and the button that sends it.
#[view]
struct Composer<F: Fn(String) + Clone + 'static> {
    send: F,
    #[state]
    text: String,
}
impl<F: Fn(String) + Clone + 'static> View for Composer<F> {
    fn body(self) -> impl View {
        let is_empty = self.text.get().trim().is_empty();
        ui! {
            HStack(alignment: .bottom, spacing: 8) {
                TextField("Message", text: $text, axis: .vertical)
                    .lineLimit(1..=5)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 11)
                    .glassEffect(in: .rect(cornerRadius: 22))
                Button("Send", systemImage: "arrow.up") {
                    (self.send)(self.text.get().trim().to_string());
                    self.text = "";
                }
                .labelStyle(.iconOnly)
                .font(.headline)
                .buttonStyle(.borderedProminent)
                .buttonBorderShape(.circle)
                .controlSize(.large)
                .tint(.violet)
                .disabled(is_empty)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
        }
    }
}
