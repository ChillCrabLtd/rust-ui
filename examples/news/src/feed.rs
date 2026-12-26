//! What Wikipedia shows on its front page today. It is free to use, needs no
//! key, and is told nothing about the reader but the language.

use rustui::platform::{UrlError, UrlErrorKind};
use rustui::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Feed {
    /// The article of the day, which not every language has.
    #[serde(rename = "tfa")]
    pub featured: Option<Article>,
    #[serde(rename = "mostread")]
    most_read: Option<MostRead>,
    #[serde(default, rename = "onthisday")]
    pub events: Vec<Event>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct MostRead {
    articles: Vec<Article>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Article {
    #[serde(rename = "pageid")]
    pub id: u64,
    #[serde(rename = "normalizedtitle")]
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub extract: String,
    thumbnail: Option<Thumbnail>,
    content_urls: Addresses,
    /// How often it was read yesterday.
    pub views: Option<u64>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Thumbnail {
    source: String,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Addresses {
    mobile: Address,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Address {
    page: String,
}
/// Something that happened on this day in another year.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Event {
    pub year: i32,
    pub text: String,
    #[serde(default)]
    pages: Vec<Article>,
}
impl Feed {
    pub fn most_read(&self) -> &[Article] {
        self.most_read.as_ref().map_or(&[], |m| &m.articles)
    }
}
impl Article {
    pub fn picture(&self) -> Option<String> {
        self.thumbnail.as_ref().map(|t| t.source.clone())
    }
    pub fn url(&self) -> String {
        self.content_urls.mobile.page.clone()
    }
}
impl Event {
    /// The article that says the most about it.
    pub fn article(&self) -> Option<&Article> {
        self.pages.first()
    }
}

/// Why there is nothing new to show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Offline,
    /// The server is slow, says no, or something that nobody understands.
    Server,
}
impl From<UrlError> for Problem {
    fn from(e: UrlError) -> Self {
        if e.kind == UrlErrorKind::NotConnectedToInternet { Problem::Offline } else { Problem::Server }
    }
}

/// The feed of one language. The last one is kept as a file, so that there is
/// something to read at once, and without a connection.
#[observable]
#[derive(Debug)]
pub struct Today {
    #[observation_ignored]
    language: String,
    #[observation_ignored]
    folder: PathBuf,
    pub feed: Option<Feed>,
    pub problem: Option<Problem>,
}
impl Today {
    pub fn new(language: &str, folder: PathBuf) -> Self {
        let kept = fs::read(folder.join(format!("{language}.json"))).ok();
        Today(language, folder, kept.and_then(|data| serde_json::from_slice(&data).ok()), None)
    }
    /// Asks for the feed of today, and for the one of yesterday if that is still
    /// being made.
    pub async fn load(&self) {
        let mut result = Err(Problem::Server);
        for days_ago in 0..=1 {
            result = self.fetch(Date::now().adding_days(-days_ago)).await;
            if result != Err(Problem::Server) {
                break;
            }
        }
        match result {
            Ok(mut feed) => {
                // What was read most is only known in the course of the day.
                if feed.most_read.is_none()
                    && let Ok(before) = self.fetch(Date::now().adding_days(-1)).await
                {
                    feed.most_read = before.most_read;
                }
                self.keep(&feed);
                self.feed.set(Some(feed));
                self.problem.set(None);
            }
            Err(problem) => self.problem.set(Some(problem)),
        }
    }
    async fn fetch(&self, day: Date) -> Result<Feed, Problem> {
        let url = format!("https://{}.wikipedia.org/api/rest_v1/feed/featured/{}/{:02}/{:02}", self.language, day.year(), day.month(), day.day());
        let (data, response) = UrlSession::shared().data(url).await?;
        if !response.is_success() {
            return Err(Problem::Server);
        }
        serde_json::from_slice(&data).map_err(|_| Problem::Server)
    }
    /// Without the file there is only nothing to read next time.
    fn keep(&self, feed: &Feed) {
        let Ok(data) = serde_json::to_vec(feed) else { return };
        _ = fs::create_dir_all(&self.folder).and_then(|()| fs::write(self.folder.join(format!("{}.json", self.language)), data));
    }
}
