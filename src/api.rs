use crate::model::{Bus, MediaItem, MediaKind, SavedSession, Source, UiMsg};
use chrono::{DateTime, Utc};
use eframe::egui;
use reqwest::{Client, Response};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, fmt, time::Duration};

pub const DEFAULT_SERVICE: &str = "https://bsky.social";
const APPVIEW: &str = "https://public.api.bsky.app";

#[derive(Debug)]
pub struct HttpError {
    pub status: u16,
    pub code: String,
    pub message: String,
}

#[derive(Debug)]
pub enum ApiError {
    Http(HttpError),
    Network(String),
    Format(String),
    SessionExpired,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Http(e) => {
                let detail = if e.message.is_empty() { e.code.clone() } else { e.message.clone() };
                if detail.is_empty() {
                    write!(f, "HTTP {}", e.status)
                } else {
                    write!(f, "{} (HTTP {})", detail, e.status)
                }
            }
            ApiError::Network(e) => write!(f, "Network error: {e}"),
            ApiError::Format(e) => write!(f, "{e}"),
            ApiError::SessionExpired => write!(f, "Session expired, please sign in again"),
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Network(e.to_string())
    }
}

pub fn build_client() -> Client {
    Client::builder()
        .user_agent("BlueskySaver/0.7")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("HTTP client")
}

pub fn normalize_service(input: &str) -> String {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return DEFAULT_SERVICE.to_string();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

pub async fn check(response: Response) -> Result<Response, ApiError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let code = parsed.get("error").and_then(Value::as_str).unwrap_or("").to_string();
    let message = parsed
        .get("message")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| if parsed.is_null() { body.chars().take(200).collect() } else { String::new() });
    Err(ApiError::Http(HttpError { status: status.as_u16(), code, message }))
}

#[derive(Deserialize)]
struct SessionResponse {
    #[serde(rename = "accessJwt")]
    access_jwt: String,
    #[serde(rename = "refreshJwt")]
    refresh_jwt: String,
    did: String,
    handle: String,
}

pub async fn login(client: &Client, service: &str, identifier: &str, password: &str) -> Result<SavedSession, ApiError> {
    let response = client
        .post(format!("{service}/xrpc/com.atproto.server.createSession"))
        .json(&json!({ "identifier": identifier, "password": password }))
        .send()
        .await?;
    let response = match check(response).await {
        Err(ApiError::Http(e)) if e.status == 401 || e.code == "AuthenticationRequired" => {
            return Err(ApiError::Format("Wrong handle or App Password".into()))
        }
        other => other?,
    };
    let s: SessionResponse = response.json().await?;
    Ok(SavedSession {
        access_jwt: s.access_jwt,
        refresh_jwt: s.refresh_jwt,
        did: s.did,
        handle: s.handle,
        service: service.to_string(),
    })
}

pub struct Authed {
    client: Client,
    bus: Bus,
    pub session: SavedSession,
}

impl Authed {
    pub fn new(client: Client, bus: Bus, session: SavedSession) -> Self {
        Self { client, bus, session }
    }

    async fn refresh(&mut self) -> Result<(), ApiError> {
        let response = self
            .client
            .post(format!("{}/xrpc/com.atproto.server.refreshSession", self.session.service))
            .bearer_auth(&self.session.refresh_jwt)
            .send()
            .await?;
        let response = match check(response).await {
            Err(ApiError::Http(e)) if e.status == 400 || e.status == 401 => return Err(ApiError::SessionExpired),
            other => other?,
        };
        let s: SessionResponse = response.json().await?;
        self.session.access_jwt = s.access_jwt;
        self.session.refresh_jwt = s.refresh_jwt;
        self.session.did = s.did;
        self.session.handle = s.handle;
        self.bus.send(UiMsg::Session(self.session.clone()));
        Ok(())
    }

    pub async fn get(&mut self, nsid: &str, query: &[(&str, String)]) -> Result<Value, ApiError> {
        let mut refreshed = false;
        let mut waits = 0;
        loop {
            let response = self
                .client
                .get(format!("{}/xrpc/{}", self.session.service, nsid))
                .bearer_auth(&self.session.access_jwt)
                .query(query)
                .send()
                .await?;
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            match check(response).await {
                Ok(r) => return Ok(r.json().await?),
                Err(ApiError::Http(e)) if e.status == 429 && waits < 3 => {
                    waits += 1;
                    tokio::time::sleep(Duration::from_secs(retry_after.unwrap_or(5).clamp(1, 60))).await;
                }
                Err(ApiError::Http(e)) if e.status == 401 || e.code == "ExpiredToken" => {
                    if refreshed {
                        return Err(ApiError::SessionExpired);
                    }
                    refreshed = true;
                    self.refresh().await?;
                }
                Err(e) => return Err(e),
            }
        }
    }

    async fn posts(&mut self, uris: &[String]) -> Result<Vec<Value>, ApiError> {
        let query: Vec<(&str, String)> = uris.iter().map(|u| ("uris", u.clone())).collect();
        let value = match self.get("app.bsky.feed.getPosts", &query).await {
            Ok(v) => v,
            Err(ApiError::SessionExpired) => return Err(ApiError::SessionExpired),
            Err(_) => {
                let response = self
                    .client
                    .get(format!("{APPVIEW}/xrpc/app.bsky.feed.getPosts"))
                    .query(&query)
                    .send()
                    .await?;
                check(response).await?.json::<Value>().await?
            }
        };
        value
            .get("posts")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| ApiError::Format("getPosts returned an unexpected response".into()))
    }
}

struct Found {
    kind: MediaKind,
    url: String,
    preview: String,
    alt: String,
}

fn str_of(value: Option<&Value>, key: &str) -> String {
    value.and_then(|v| v.get(key)).and_then(Value::as_str).unwrap_or("").to_string()
}

fn collect_embed(embed: Option<&Value>, out: &mut Vec<Found>) {
    let Some(embed) = embed else { return };
    match embed.get("$type").and_then(Value::as_str).unwrap_or("") {
        "app.bsky.embed.recordWithMedia#view" => collect_embed(embed.get("media"), out),
        "app.bsky.embed.images#view" => {
            for image in embed.get("images").and_then(Value::as_array).into_iter().flatten() {
                let full = str_of(Some(image), "fullsize");
                let thumb = str_of(Some(image), "thumb");
                let url = if full.is_empty() { thumb.clone() } else { full };
                if url.is_empty() {
                    continue;
                }
                let preview = if thumb.is_empty() { url.replace("/img/feed_fullsize/", "/img/feed_thumbnail/") } else { thumb };
                out.push(Found { kind: MediaKind::Image, url, preview, alt: str_of(Some(image), "alt") });
            }
        }
        "app.bsky.embed.video#view" => {
            let url = str_of(Some(embed), "playlist");
            if !url.is_empty() {
                out.push(Found {
                    kind: MediaKind::Video,
                    url,
                    preview: str_of(Some(embed), "thumbnail"),
                    alt: str_of(Some(embed), "alt"),
                });
            }
        }
        "app.bsky.embed.external#view" => {
            let external = embed.get("external");
            let url = str_of(external, "uri");
            let path = url.split('?').next().unwrap_or("").to_ascii_lowercase();
            if path.ends_with(".gif") {
                out.push(Found {
                    kind: MediaKind::Image,
                    preview: str_of(external, "thumb"),
                    alt: str_of(external, "title"),
                    url,
                });
            }
        }
        _ => {}
    }
}

fn parse_time(value: Option<&str>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value?).ok().map(|d| d.with_timezone(&Utc))
}

pub async fn fetch_media(api: &mut Authed, source: Source, bus: &Bus) -> Result<Vec<MediaItem>, ApiError> {
    let mut refs: Vec<(String, DateTime<Utc>)> = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0usize;
    loop {
        pages += 1;
        if pages > 10_000 {
            return Err(ApiError::Format("Pagination safety limit reached".into()));
        }
        let mut query = vec![("limit", "100".to_string())];
        if let Some(c) = &cursor {
            query.push(("cursor", c.clone()));
        }
        let (nsid, list_key) = match source {
            Source::Bookmarks => ("app.bsky.bookmark.getBookmarks", "bookmarks"),
            Source::Likes => {
                query.push(("repo", api.session.did.clone()));
                query.push(("collection", "app.bsky.feed.like".into()));
                ("com.atproto.repo.listRecords", "records")
            }
            Source::User => return Err(ApiError::Format("Unsupported source".into())),
        };
        let page = api.get(nsid, &query).await?;
        let entries = page
            .get(list_key)
            .and_then(Value::as_array)
            .ok_or_else(|| ApiError::Format("The API returned an unexpected list format".into()))?;
        for entry in entries {
            let (uri, created) = match source {
                Source::Bookmarks => (
                    entry
                        .get("subject")
                        .and_then(|s| s.get("uri"))
                        .or_else(|| entry.get("item").and_then(|s| s.get("uri")))
                        .and_then(Value::as_str),
                    entry.get("createdAt").and_then(Value::as_str),
                ),
                Source::Likes => {
                    let value = entry.get("value");
                    (
                        value.and_then(|v| v.get("subject")).and_then(|s| s.get("uri")).and_then(Value::as_str),
                        value.and_then(|v| v.get("createdAt")).and_then(Value::as_str),
                    )
                }
                Source::User => (None, None),
            };
            if let (Some(uri), Some(time)) = (uri, parse_time(created)) {
                if seen.insert(uri.to_string()) {
                    refs.push((uri.to_string(), time));
                }
            }
        }
        bus.send(UiMsg::FetchProgress(format!("Reading {}: {} records found", source.label().to_lowercase(), refs.len())));
        cursor = page.get("cursor").and_then(Value::as_str).map(str::to_owned);
        if cursor.is_none() || entries.is_empty() {
            break;
        }
    }

    let total = refs.len();
    let mut items = Vec::new();
    for (chunk_index, chunk) in refs.chunks(25).enumerate() {
        let uris: Vec<String> = chunk.iter().map(|r| r.0.clone()).collect();
        let posts = api.posts(&uris).await?;
        let by_uri: HashMap<&str, &Value> = posts
            .iter()
            .filter_map(|p| p.get("uri").and_then(Value::as_str).map(|u| (u, p)))
            .collect();
        for (uri, added) in chunk {
            let Some(post) = by_uri.get(uri.as_str()) else { continue };
            let author = post
                .get("author")
                .and_then(|a| a.get("handle"))
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let record = post.get("record");
            let text = str_of(record, "text");
            let post_date = parse_time(record.and_then(|r| r.get("createdAt")).and_then(Value::as_str));
            let mut found = Vec::new();
            collect_embed(post.get("embed"), &mut found);
            for (index, f) in found.into_iter().enumerate() {
                items.push(MediaItem {
                    id: format!("{}:{}:{}", source.key(), uri, index),
                    uri: uri.clone(),
                    index,
                    media_url: f.url,
                    preview_url: f.preview,
                    added: *added,
                    post_date,
                    kind: f.kind,
                    author: author.clone(),
                    text: text.clone(),
                    alt: f.alt,
                });
            }
        }
        let done = ((chunk_index + 1) * 25).min(total);
        bus.send(UiMsg::FetchProgress(format!("Resolving posts: {done} of {total}")));
    }
    Ok(items)
}

pub async fn fetch_preview(client: &Client, url: &str) -> Result<egui::ColorImage, String> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let bytes = check(response).await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Preview is too large".into());
    }
    tokio::task::spawn_blocking(move || {
        let decoded = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
        let thumb = decoded.thumbnail(320, 320).to_rgba8();
        let size = [thumb.width() as usize, thumb.height() as usize];
        Ok(egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_raw()))
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn parse_actor(input: &str) -> Option<String> {
    let mut text = input.trim();
    if let Some(pos) = text.find("/profile/") {
        text = &text[pos + "/profile/".len()..];
        text = text.split(['/', '?', '#']).next().unwrap_or("");
    }
    let text = text.trim().trim_start_matches('@');
    if text.starts_with("did:") || text.contains('.') {
        Some(text.to_string())
    } else {
        None
    }
}

pub async fn fetch_user_media(api: &mut Authed, actor: &str, bus: &Bus) -> Result<Vec<MediaItem>, ApiError> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0usize;
    loop {
        pages += 1;
        if pages > 10_000 {
            return Err(ApiError::Format("Pagination safety limit reached".into()));
        }
        let mut query = vec![
            ("actor", actor.to_string()),
            ("filter", "posts_with_media".to_string()),
            ("limit", "100".to_string()),
        ];
        if let Some(c) = &cursor {
            query.push(("cursor", c.clone()));
        }
        let page = api.get("app.bsky.feed.getAuthorFeed", &query).await?;
        let feed = page
            .get("feed")
            .and_then(Value::as_array)
            .ok_or_else(|| ApiError::Format("The API returned an unexpected feed format".into()))?;
        for entry in feed {
            let is_repost = entry
                .get("reason")
                .and_then(|r| r.get("$type"))
                .and_then(Value::as_str)
                .map(|t| t == "app.bsky.feed.defs#reasonRepost")
                .unwrap_or(false);
            if is_repost {
                continue;
            }
            let Some(post) = entry.get("post") else { continue };
            let Some(uri) = post.get("uri").and_then(Value::as_str) else { continue };
            if !seen.insert(uri.to_string()) {
                continue;
            }
            let record = post.get("record");
            let Some(created) = parse_time(record.and_then(|r| r.get("createdAt")).and_then(Value::as_str)) else {
                continue;
            };
            let author = post
                .get("author")
                .and_then(|a| a.get("handle"))
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let text = str_of(record, "text");
            let mut found = Vec::new();
            collect_embed(post.get("embed"), &mut found);
            for (index, f) in found.into_iter().enumerate() {
                items.push(MediaItem {
                    id: format!("{}:{}:{}", Source::User.key(), uri, index),
                    uri: uri.to_string(),
                    index,
                    media_url: f.url,
                    preview_url: f.preview,
                    added: created,
                    post_date: Some(created),
                    kind: f.kind,
                    author: author.clone(),
                    text: text.clone(),
                    alt: f.alt,
                });
            }
        }
        bus.send(UiMsg::FetchProgress(format!("Reading @{actor}: {} media files found", items.len())));
        cursor = page.get("cursor").and_then(Value::as_str).map(str::to_owned);
        if cursor.is_none() || feed.is_empty() {
            break;
        }
    }
    Ok(items)
}
