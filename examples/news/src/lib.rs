//! What is new on Wikipedia today: data from the network with pictures, and
//! something to see while it loads, when it fails and without a connection.

mod feed;

pub use feed::{Article, Event, Feed, Problem, Today};
use rustui::prelude::*;
use rustui::system::caches_directory;
use std::path::PathBuf;

rustui::app!(App(caches_directory().join("feed")));
rustui::resources!();

#[view]
pub struct App {
    /// Where the last feed is kept.
    folder: PathBuf,
    #[environment]
    locale: Locale,
}
impl View for App {
    fn body(self) -> impl View {
        let language = if self.locale.identifier().starts_with("vi") { "vi" } else { "en" };
        ui! { Front(language, self.folder.clone()).id(language).tint(.sea) }
    }
}

#[view]
struct Front {
    language: String,
    folder: PathBuf,
    #[state_object(Today::new(&language, folder))]
    today: Today,
    #[environment(HorizontalSizeClass)]
    across: UserInterfaceSizeClass,
    #[namespace]
    space: Namespace,
}
impl View for Front {
    fn body(self) -> impl View {
        let is_offline = !NetworkMonitor::shared().is_connected.get() || self.today.problem.get() == Some(Problem::Offline);
        ui! {
            NavigationStack {
                Group {
                    match (self.today.feed.get(), self.today.problem.get()) {
                        (Some(feed), problem) => ScrollView {
                            VStack(alignment: .leading, spacing: 28) {
                                if is_offline {
                                    Notice("You are offline. This is what was loaded last.", "wifi")
                                } else if problem.is_some() {
                                    Notice("Wikipedia does not answer. This is what was loaded last.", "exclamationmark.triangle")
                                }
                                Stories(feed, *self.across == UserInterfaceSizeClass::Regular, self.space)
                            }
                            .padding(16)
                        }
                        (None, None) => ProgressView("Loading").frame(maxWidth: .infinity, maxHeight: .infinity)
                        (None, Some(problem)) => ContentUnavailableView {
                            if problem == Problem::Offline { Label("You are offline", systemImage: "wifi") } else { Label("Wikipedia does not answer", systemImage: "exclamationmark.triangle") }
                        } description: {
                            Text(if problem == Problem::Offline { "Connect to the internet and try again." } else { "Try again in a moment." })
                        } actions: {
                            Button("Try again") { self.reload() }.buttonStyle(.borderedProminent).tint(.deepSea)
                        }
                    }
                }
                .background(Color.systemGroupedBackground.ignoresSafeArea())
                .navigationTitle("Today")
                .refreshable { self.today.load().await }
            }
            .task { self.today.load().await }
        }
    }
}
impl Front {
    fn reload(&self) {
        let today = (*self.today).clone();
        today.problem.set(None);
        Task::new(async move { today.load().await });
    }
}

#[view]
struct Notice {
    text: LocalizedStringResource,
    icon: &'static str,
}
impl View for Notice {
    fn body(self) -> impl View {
        ui! {
            Label(self.text, systemImage: self.icon)
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
    }
}

#[view]
struct Stories {
    feed: Feed,
    is_wide: bool,
    space: Namespace,
}
impl View for Stories {
    fn body(self) -> impl View {
        let columns = [GridItem::adaptive(320)];
        ui! {
            if let Some(article) = self.feed.featured.clone() {
                Opens(article.clone(), self.space) { Hero(article, self.is_wide) }
            }
            if !self.feed.most_read().is_empty() {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Most read").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    LazyVGrid(columns: columns, spacing: 12) {
                        ForEach(self.feed.most_read().iter().take(20).cloned().enumerate(), id: |(_, a)| a.id) { |(i, article)|
                            Opens(article.clone(), self.space) { Row(i + 1, article) }
                        }
                    }
                }
            }
            if !self.feed.events.is_empty() {
                VStack(alignment: .leading, spacing: 12) {
                    Text("On this day").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    LazyVGrid(columns: columns, spacing: 12) {
                        ForEach(self.feed.events.iter().take(12).cloned().enumerate(), id: |(i, _)| *i) { |(_, event)|
                            if let Some(article) = event.article().cloned() {
                                Opens(article, self.space) { EventCard(event) }
                            } else {
                                EventCard(event)
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Something that leads to the page of an article, which grows out of it.
#[view]
struct Opens<C: View> {
    article: Article,
    space: Namespace,
    content: C,
}
impl<C: View> View for Opens<C> {
    fn body(self) -> impl View {
        ui! {
            NavigationLink {
                ArticlePage(self.article.clone()).navigationTransition(.zoom(sourceID: self.article.id, in: self.space))
            } label: {
                self.content.clone().matchedTransitionSource(id: self.article.id, in: self.space)
            }
            .buttonStyle(.plain)
        }
    }
}

/// The article of the day: a large picture with text below it, or beside it.
#[view]
struct Hero {
    article: Article,
    is_wide: bool,
}
impl View for Hero {
    fn body(self) -> impl View {
        let layout = if self.is_wide { AnyLayout(HStackLayout().spacing(0)) } else { AnyLayout(VStackLayout().spacing(0)) };
        ui! {
            layout {
                Photo(self.article.picture()).frame(height: if self.is_wide { 320 } else { 220 })
                VStack(alignment: .leading, spacing: 8) {
                    Text("Article of the day").font(.footnote.weight(.semibold)).foregroundStyle(.sea)
                    Text(self.article.title.clone()).font(.title.bold())
                    Text(self.article.extract.clone()).foregroundStyle(.secondary).lineLimit(if self.is_wide { 8 } else { 4 })
                }
                .padding(18)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .background(.secondarySystemGroupedBackground)
            .clipShape(RoundedRectangle(cornerRadius: 26))
        }
    }
}

#[view]
struct Row {
    place: usize,
    article: Article,
}
impl View for Row {
    fn body(self) -> impl View {
        ui! {
            HStack(spacing: 14) {
                Photo(self.article.picture()).frame(width: 64, height: 64).clipShape(RoundedRectangle(cornerRadius: 14))
                VStack(alignment: .leading, spacing: 3) {
                    Text(self.article.title.clone()).font(.headline).lineLimit(2)
                    if let Some(text) = self.article.description.clone() {
                        Text(text).font(.subheadline).foregroundStyle(.secondary).lineLimit(1)
                    }
                    if let Some(views) = self.article.views {
                        Text("{views} readers").font(.caption).foregroundStyle(.secondary)
                    }
                }
                Spacer(minLength: 0)
                Text(self.place, format: .number).font(.title2.bold().monospacedDigit()).foregroundStyle(.tertiary).accessibilityHidden(true)
            }
            .padding(12)
            .frame(maxHeight: .infinity)
            .background(.secondarySystemGroupedBackground, in: .rect(cornerRadius: 22))
        }
    }
}

#[view]
struct EventCard {
    event: Event,
}
impl View for EventCard {
    fn body(self) -> impl View {
        ui! {
            HStack(alignment: .firstTextBaseline, spacing: 14) {
                Text(self.event.year.to_string()).font(.headline.monospacedDigit()).foregroundStyle(.sea).frame(minWidth: 48, alignment: .leading)
                Text(self.event.text.clone()).font(.subheadline)
                Spacer(minLength: 0)
            }
            .padding(16)
            .frame(maxHeight: .infinity, alignment: .top)
            .background(.secondarySystemGroupedBackground, in: .rect(cornerRadius: 22))
        }
    }
}

/// A picture that fills its frame, or something in its place.
#[view]
struct Photo {
    url: Option<String>,
}
impl View for Photo {
    fn body(self) -> impl View {
        ui! {
            Color.quaternarySystemFill
                .overlay {
                    if self.url.is_some() {
                        AsyncImage(url: self.url.clone(), transaction: .easeOut(duration: 0.25)) { |phase|
                            match phase {
                                AsyncImagePhase::Success(image) => image.resizable().scaledToFill()
                                AsyncImagePhase::Failure(_) => Image(systemName: "photo").foregroundStyle(.tertiary)
                                AsyncImagePhase::Empty => ProgressView()
                            }
                        }
                    } else {
                        Image(systemName: "doc.text").foregroundStyle(.tertiary)
                    }
                }
                .clipped()
                .accessibilityHidden(true)
        }
    }
}

#[view]
struct ArticlePage {
    article: Article,
}
impl View for ArticlePage {
    fn body(self) -> impl View {
        let url = self.article.url();
        ui! {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if self.article.picture().is_some() {
                        Photo(self.article.picture()).frame(height: 300).clipShape(RoundedRectangle(cornerRadius: 26))
                    }
                    VStack(alignment: .leading, spacing: 4) {
                        Text(self.article.title.clone()).font(.largeTitle.bold())
                        if let Some(text) = self.article.description.clone() { Text(text).font(.title3).foregroundStyle(.secondary) }
                    }
                    Text(self.article.extract.clone()).lineSpacing(5).textSelection(.enabled)
                    Link("Read on Wikipedia", destination: url.clone()).buttonStyle(.borderedProminent).controlSize(.large).tint(.deepSea)
                    Text("From Wikipedia, under the licence CC BY-SA 4.0.").font(.footnote).foregroundStyle(.secondary)
                }
                .padding(16)
                .frame(maxWidth: 680)
                .frame(maxWidth: .infinity)
            }
            .navigationTitle("")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ShareLink("Share", item: url) }
        }
    }
}
