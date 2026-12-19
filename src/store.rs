use crate::model::{MediaItem, MediaKind, SavedSession, Source};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const APP_NAME: &str = "bluesky-saver";

#[derive(Clone, Debug)]
pub struct Paths {
    pub base: PathBuf,
    pub session: PathBuf,
    pub prefs: PathBuf,
    pub db: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_NAME);
        let _ = fs::create_dir_all(&base);
        Self {
            session: base.join("session.json"),
            prefs: base.join("preferences.json"),
            db: base.join("archive.sqlite3"),
            base,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub dark_theme: Option<bool>,
    #[serde(default)]
    pub accent: usize,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default = "default_true")]
    pub newest_first: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            dark_theme: None,
            accent: 0,
            folder: None,
            newest_first: true,
        }
    }
}

pub fn load_prefs(path: &Path) -> Prefs {
    let mut prefs: Prefs = fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    prefs.accent = prefs.accent.min(crate::theme::ACCENTS.len() - 1);
    prefs
}

pub fn save_prefs(path: &Path, prefs: &Prefs) {
    if let Ok(bytes) = serde_json::to_vec_pretty(prefs) {
        let _ = fs::write(path, bytes);
    }
}

pub fn load_session(path: &Path) -> Option<SavedSession> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub fn save_session(path: &Path, session: &SavedSession) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(session).map_err(|e| e.to_string())?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
    }
    file.write_all(&bytes).map_err(|e| e.to_string())
}

pub fn delete_session(path: &Path) {
    let _ = fs::remove_file(path);
}

fn open_db(path: &Path) -> Result<Connection, String> {
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    db.execute_batch(
        "DROP TABLE IF EXISTS media;
         CREATE TABLE IF NOT EXISTS media_items(
             id TEXT PRIMARY KEY,
             source TEXT NOT NULL,
             uri TEXT NOT NULL,
             idx INTEGER NOT NULL,
             media_url TEXT NOT NULL,
             preview_url TEXT NOT NULL,
             added_at TEXT NOT NULL,
             post_date TEXT,
             kind TEXT NOT NULL,
             author TEXT NOT NULL,
             body TEXT NOT NULL,
             alt TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_media_items_source ON media_items(source, added_at);",
    )
    .map_err(|e| e.to_string())?;
    Ok(db)
}

pub fn replace_cache(path: &Path, source: Source, items: &[MediaItem]) -> Result<(), String> {
    let db = open_db(path)?;
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM media_items WHERE source = ?1", [source.key()])
        .map_err(|e| e.to_string())?;
    {
        let mut insert = tx
            .prepare(
                "INSERT OR REPLACE INTO media_items(id, source, uri, idx, media_url, preview_url, added_at, post_date, kind, author, body, alt)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )
            .map_err(|e| e.to_string())?;
        for x in items {
            insert
                .execute(params![
                    x.id,
                    source.key(),
                    x.uri,
                    x.index as i64,
                    x.media_url,
                    x.preview_url,
                    x.added.to_rfc3339(),
                    x.post_date.map(|d| d.to_rfc3339()),
                    x.kind.key(),
                    x.author,
                    x.text,
                    x.alt
                ])
                .map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

pub fn load_cache(path: &Path, source: Source) -> Result<Vec<MediaItem>, String> {
    let db = open_db(path)?;
    let mut statement = db
        .prepare(
            "SELECT id, uri, idx, media_url, preview_url, added_at, post_date, kind, author, body, alt
             FROM media_items WHERE source = ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = statement
        .query_map([source.key()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for row in rows {
        let (id, uri, idx, media_url, preview_url, added, post, kind, author, text, alt) =
            row.map_err(|e| e.to_string())?;
        let Ok(added) = DateTime::parse_from_rfc3339(&added) else {
            continue;
        };
        items.push(MediaItem {
            id,
            uri,
            index: idx.max(0) as usize,
            media_url,
            preview_url,
            added: added.with_timezone(&Utc),
            post_date: post
                .and_then(|d| DateTime::parse_from_rfc3339(&d).ok())
                .map(|d| d.with_timezone(&Utc)),
            kind: MediaKind::from_key(&kind),
            author,
            text,
            alt,
        });
    }
    Ok(items)
}
