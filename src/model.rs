use chrono::{DateTime, Utc};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Bookmarks,
    Likes,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Bookmarks => "Bookmarks",
            Source::Likes => "Likes",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Source::Bookmarks => "bookmark",
            Source::Likes => "like",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaKind {
    Image,
    Video,
}

impl MediaKind {
    pub fn key(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
        }
    }

    pub fn from_key(key: &str) -> Self {
        if key == "video" {
            MediaKind::Video
        } else {
            MediaKind::Image
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KindFilter {
    All,
    Images,
    Videos,
}

impl KindFilter {
    pub fn matches(self, kind: MediaKind) -> bool {
        match self {
            KindFilter::All => true,
            KindFilter::Images => kind == MediaKind::Image,
            KindFilter::Videos => kind == MediaKind::Video,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MediaItem {
    pub id: String,
    pub uri: String,
    pub index: usize,
    pub media_url: String,
    pub preview_url: String,
    pub added: DateTime<Utc>,
    pub post_date: Option<DateTime<Utc>>,
    pub kind: MediaKind,
    pub author: String,
    pub text: String,
    pub alt: String,
}

impl MediaItem {
    pub fn extension(&self) -> &'static str {
        if self.kind == MediaKind::Video {
            return "mp4";
        }
        let lower = self.media_url.to_ascii_lowercase();
        let path = lower.split('?').next().unwrap_or("");
        if path.ends_with(".gif") {
            return "gif";
        }
        match path.rsplit('@').next() {
            Some("png") if path.contains('@') => "png",
            Some("webp") if path.contains('@') => "webp",
            _ => "jpg",
        }
    }

    pub fn file_name(&self) -> String {
        let when = self
            .added
            .with_timezone(&chrono::Local)
            .format("%Y%m%d-%H%M%S");
        let record = self.uri.rsplit('/').next().unwrap_or("post");
        format!(
            "{}_{}_{}_{}.{}",
            when,
            sanitize(&self.author),
            sanitize(record),
            self.index + 1,
            self.extension()
        )
    }
}

pub fn sanitize(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "unknown".into()
    } else {
        cleaned
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedSession {
    pub access_jwt: String,
    pub refresh_jwt: String,
    pub did: String,
    pub handle: String,
    pub service: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Info,
            text: text.into(),
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Success,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            kind: NoticeKind::Error,
            text: text.into(),
        }
    }
}

pub enum UiMsg {
    Session(SavedSession),
    LoggedIn(SavedSession),
    SessionLost(String),
    FetchProgress(String),
    Items(Source, Vec<MediaItem>),
    Preview(String, egui::ColorImage),
    PreviewFailed(String),
    DownloadProgress {
        done: usize,
        total: usize,
        label: String,
    },
    Finished(Notice),
    Failed(String),
    Folder(String),
}

#[derive(Clone)]
pub struct Bus {
    tx: Sender<UiMsg>,
    ctx: egui::Context,
}

impl Bus {
    pub fn new(tx: Sender<UiMsg>, ctx: egui::Context) -> Self {
        Self { tx, ctx }
    }

    pub fn send(&self, message: UiMsg) {
        let _ = self.tx.send(message);
        self.ctx.request_repaint();
    }
}
