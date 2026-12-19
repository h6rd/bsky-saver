use crate::model::{Bus, MediaItem, MediaKind, Notice, UiMsg};
use futures_util::{stream, StreamExt};
use reqwest::Client;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PARALLEL: usize = 3;

enum Outcome {
    Saved,
    Existing,
    Cancelled,
    Failed(String),
}

pub async fn run(
    client: Client,
    items: Vec<MediaItem>,
    folder: PathBuf,
    cancel: Arc<AtomicBool>,
    bus: Bus,
) {
    let total = items.len();
    if let Err(e) = tokio::fs::create_dir_all(&folder).await {
        bus.send(UiMsg::Finished(Notice::error(format!(
            "Could not create folder: {e}"
        ))));
        return;
    }
    let mut saved = 0usize;
    let mut existing = 0usize;
    let mut cancelled = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut done = 0usize;

    let mut results = stream::iter(items.into_iter().map(|item| {
        let client = client.clone();
        let folder = folder.clone();
        let cancel = cancel.clone();
        async move {
            let label = format!("{} · {}", item.author, item.file_name());
            let outcome = if cancel.load(Ordering::Relaxed) {
                Outcome::Cancelled
            } else {
                match download_one(&client, &item, &folder, &cancel).await {
                    Ok(outcome) => outcome,
                    Err(e) => Outcome::Failed(format!("{} — {}", item.file_name(), e)),
                }
            };
            (label, outcome)
        }
    }))
    .buffer_unordered(PARALLEL);

    while let Some((label, outcome)) = results.next().await {
        done += 1;
        match outcome {
            Outcome::Saved => saved += 1,
            Outcome::Existing => existing += 1,
            Outcome::Cancelled => cancelled += 1,
            Outcome::Failed(e) => failures.push(e),
        }
        bus.send(UiMsg::DownloadProgress { done, total, label });
    }

    if !failures.is_empty() {
        let log = folder.join("download-errors.txt");
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
        {
            let _ = writeln!(file, "# {stamp}");
            for line in &failures {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    let mut text = format!("Saved: {saved}");
    if existing > 0 {
        text.push_str(&format!(" · already existed: {existing}"));
    }
    if !failures.is_empty() {
        text.push_str(&format!(" · errors: {}", failures.len()));
    }
    let notice = if cancelled > 0 {
        text.push_str(&format!(" · skipped after stop: {cancelled}"));
        Notice::info(format!("Stopped. {text}"))
    } else if failures.is_empty() {
        Notice::success(format!("Done. {text}"))
    } else {
        Notice::error(format!(
            "Finished with errors. {text}. See download-errors.txt"
        ))
    };
    bus.send(UiMsg::Finished(notice));
}

async fn download_one(
    client: &Client,
    item: &MediaItem,
    folder: &Path,
    cancel: &AtomicBool,
) -> Result<Outcome, String> {
    let path = folder.join(item.file_name());
    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Ok(Outcome::Existing);
    }
    let tmp = folder.join(format!("{}.part", item.file_name()));
    let result = match item.kind {
        MediaKind::Image => fetch_file(client, &item.media_url, &tmp, cancel).await,
        MediaKind::Video => fetch_video(&item.media_url, &tmp, cancel).await,
    };
    match result {
        Ok(true) => {
            tokio::fs::rename(&tmp, &path)
                .await
                .map_err(|e| e.to_string())?;
            Ok(Outcome::Saved)
        }
        Ok(false) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Ok(Outcome::Cancelled)
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Err(e)
        }
    }
}

async fn fetch_file(
    client: &Client,
    url: &str,
    tmp: &Path,
    cancel: &AtomicBool,
) -> Result<bool, String> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(180))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let response = crate::api::check(response)
        .await
        .map_err(|e| e.to_string())?;
    let mut file = tokio::fs::File::create(tmp)
        .await
        .map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        file.write_all(&chunk.map_err(|e| e.to_string())?)
            .await
            .map_err(|e| e.to_string())?;
    }
    file.flush().await.map_err(|e| e.to_string())?;
    Ok(true)
}

async fn fetch_video(url: &str, tmp: &Path, cancel: &AtomicBool) -> Result<bool, String> {
    let mut child = tokio::process::Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            url,
            "-c",
            "copy",
            "-f",
            "mp4",
        ])
        .arg(tmp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "ffmpeg not found: sudo pacman -S ffmpeg".to_string()
            } else {
                format!("could not start ffmpeg: {e}")
            }
        })?;
    let mut stderr = child.stderr.take();
    let log = tokio::spawn(async move {
        let mut text = String::new();
        if let Some(pipe) = stderr.as_mut() {
            let _ = pipe.read_to_string(&mut text).await;
        }
        text
    });
    let status = loop {
        tokio::select! {
            status = child.wait() => break status.map_err(|e| e.to_string())?,
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill().await;
                    return Ok(false);
                }
            }
        }
    };
    if status.success() {
        return Ok(true);
    }
    let text = log.await.unwrap_or_default();
    let last = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("unknown error");
    Err(format!("ffmpeg: {last}"))
}
