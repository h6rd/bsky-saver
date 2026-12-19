use crate::{
    api::{self, ApiError},
    download,
    model::*,
    store::{self, Paths, Prefs},
    theme::{self, Palette, ACCENTS},
};
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use eframe::egui;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
};
use tokio::runtime::Runtime;

pub enum Preview {
    Ready(egui::TextureHandle),
    Failed,
    Loading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Idle,
    SigningIn,
    Fetching,
    Downloading,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadMode {
    All,
    Selected,
}

pub struct App {
    pub rt: Arc<Runtime>,
    pub client: reqwest::Client,
    pub bus: Bus,
    pub rx: Receiver<UiMsg>,
    pub paths: Paths,

    pub handle: String,
    pub password: String,
    pub server: String,
    pub show_password: bool,
    pub show_server: bool,
    pub session: Option<SavedSession>,

    pub source: Source,
    pub kind_filter: KindFilter,
    pub newest_first: bool,
    pub limit_dates: bool,
    pub date_from: String,
    pub date_to: String,
    pub folder: String,
    pub user_input: String,
    pub user_actor: String,

    pub items: Vec<MediaItem>,
    pub view: Vec<usize>,
    pub view_dirty: bool,
    pub selected: HashSet<String>,
    pub last_clicked: Option<usize>,
    pub from_cache: bool,

    pub previews: HashMap<String, Preview>,
    pub loading: usize,

    pub notice: Notice,
    pub progress: Option<(usize, usize)>,
    pub job: Job,
    pub cancel: Option<Arc<AtomicBool>>,

    pub dark: bool,
    pub accent: usize,
    pub palette: Palette,
    pub swatches: [egui::Color32; 6],
}

pub fn parse_date(text: &str, end_of_day: bool) -> Result<Option<DateTime<Utc>>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let date = NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(text, "%d.%m.%Y"))
        .map_err(|_| ())?;
    let naive = if end_of_day { date.and_hms_opt(23, 59, 59) } else { date.and_hms_opt(0, 0, 0) }.ok_or(())?;
    let local = Local.from_local_datetime(&naive).earliest().ok_or(())?;
    Ok(Some(local.with_timezone(&Utc)))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        theme::install_fonts(&cc.egui_ctx);

        let paths = Paths::new();
        let prefs = store::load_prefs(&paths.prefs);
        let dark = prefs
            .dark_theme
            .unwrap_or_else(|| cc.egui_ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true));
        let session = store::load_session(&paths.session);
        let (tx, rx) = mpsc::channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime");
        let folder = prefs.folder.clone().unwrap_or_else(|| {
            dirs::download_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Bluesky")
                .display()
                .to_string()
        });
        let palette = Palette::new(prefs.accent, dark);
        theme::apply(&cc.egui_ctx, &palette);

        let mut app = Self {
            rt: Arc::new(rt),
            client: api::build_client(),
            bus: Bus::new(tx, cc.egui_ctx.clone()),
            rx,
            paths,
            handle: session.as_ref().map(|s| s.handle.clone()).unwrap_or_default(),
            password: String::new(),
            server: String::new(),
            show_password: false,
            show_server: false,
            session,
            source: Source::Bookmarks,
            kind_filter: KindFilter::All,
            newest_first: prefs.newest_first,
            limit_dates: false,
            date_from: String::new(),
            date_to: String::new(),
            folder,
            user_input: String::new(),
            user_actor: String::new(),
            items: Vec::new(),
            view: Vec::new(),
            view_dirty: true,
            selected: HashSet::new(),
            last_clicked: None,
            from_cache: false,
            previews: HashMap::new(),
            loading: 0,
            notice: Notice::info("Sign in with an App Password"),
            progress: None,
            job: Job::Idle,
            cancel: None,
            dark,
            accent: prefs.accent,
            palette,
            swatches: [egui::Color32::GRAY; 6],
        };
        app.refresh_swatches();
        if app.session.is_some() {
            app.load_cache();
        }
        app
    }

    pub fn busy(&self) -> bool {
        self.job != Job::Idle
    }

    pub fn refresh_swatches(&mut self) {
        for (i, slot) in self.swatches.iter_mut().enumerate() {
            *slot = Palette::new(i, self.dark).primary;
        }
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, dark: bool, accent: usize) {
        if dark == self.dark && accent == self.accent {
            return;
        }
        self.dark = dark;
        self.accent = accent.min(ACCENTS.len() - 1);
        self.palette = Palette::new(self.accent, self.dark);
        theme::apply(ctx, &self.palette);
        self.refresh_swatches();
        self.save_prefs();
    }

    pub fn save_prefs(&self) {
        store::save_prefs(
            &self.paths.prefs,
            &Prefs {
                dark_theme: Some(self.dark),
                accent: self.accent,
                folder: Some(self.folder.clone()),
                newest_first: self.newest_first,
            },
        );
    }

    pub fn load_cache(&mut self) {
        match store::load_cache(&self.paths.db, self.source) {
            Ok(items) if !items.is_empty() => {
                self.notice = Notice::info(format!(
                    "Showing the saved list ({}). Press “Load list” to refresh",
                    items.len()
                ));
                self.items = items;
                self.from_cache = true;
            }
            _ => {
                self.items.clear();
                self.from_cache = false;
            }
        }
        self.selected.clear();
        self.rebuild_view();
    }

    pub fn rebuild_view(&mut self) {
        let mut view: Vec<usize> = (0..self.items.len())
            .filter(|&i| self.kind_filter.matches(self.items[i].kind))
            .collect();
        view.sort_by(|&a, &b| {
            let (x, y) = (&self.items[a], &self.items[b]);
            x.added.cmp(&y.added).then_with(|| x.uri.cmp(&y.uri)).then_with(|| x.index.cmp(&y.index))
        });
        if self.newest_first {
            view.reverse();
        }
        let visible: HashSet<&str> = view.iter().map(|&i| self.items[i].id.as_str()).collect();
        self.selected.retain(|id| visible.contains(id.as_str()));
        self.view = view;
        self.view_dirty = false;
        self.last_clicked = None;
    }

    pub fn login(&mut self) {
        if self.busy() {
            return;
        }
        let identifier = self.handle.trim().trim_start_matches('@').to_string();
        let password = self.password.trim().to_string();
        if identifier.is_empty() || password.is_empty() {
            return;
        }
        self.job = Job::SigningIn;
        self.notice = Notice::info("Signing in…");
        let (client, bus) = (self.client.clone(), self.bus.clone());
        let service = api::normalize_service(&self.server);
        self.rt.spawn(async move {
            match api::login(&client, &service, &identifier, &password).await {
                Ok(session) => bus.send(UiMsg::LoggedIn(session)),
                Err(e) => bus.send(UiMsg::Failed(e.to_string())),
            }
        });
    }

    pub fn logout(&mut self) {
        self.session = None;
        store::delete_session(&self.paths.session);
        self.items.clear();
        self.selected.clear();
        self.rebuild_view();
        self.notice = Notice::info("Signed out");
    }

    pub fn fetch(&mut self) {
        if self.busy() {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        let actor = if self.source == Source::User {
            match api::parse_actor(&self.user_input) {
                Some(actor) => Some(actor),
                None => {
                    self.notice = Notice::error("Enter a handle or a profile link");
                    return;
                }
            }
        } else {
            None
        };
        if let Some(actor) = &actor {
            self.user_actor = actor.clone();
        }
        self.job = Job::Fetching;
        self.notice = Notice::info(format!("Loading list: {}…", self.source.label().to_lowercase()));
        let (client, bus, source, db) = (self.client.clone(), self.bus.clone(), self.source, self.paths.db.clone());
        self.rt.spawn(async move {
            let mut authed = api::Authed::new(client, bus.clone(), session);
            let result = match &actor {
                Some(actor) => api::fetch_user_media(&mut authed, actor, &bus).await,
                None => api::fetch_media(&mut authed, source, &bus).await,
            };
            match result {
                Ok(items) => {
                    let cached = items.clone();
                    let _ = tokio::task::spawn_blocking(move || store::replace_cache(&db, source, &cached)).await;
                    bus.send(UiMsg::Items(source, items));
                }
                Err(ApiError::SessionExpired) => bus.send(UiMsg::SessionLost(ApiError::SessionExpired.to_string())),
                Err(e) => bus.send(UiMsg::Failed(e.to_string())),
            }
        });
    }

    pub fn date_range(&self) -> Result<(Option<DateTime<Utc>>, Option<DateTime<Utc>>), String> {
        if !self.limit_dates {
            return Ok((None, None));
        }
        let from = parse_date(&self.date_from, false).map_err(|_| "Invalid start date")?;
        let to = parse_date(&self.date_to, true).map_err(|_| "Invalid end date")?;
        if let (Some(a), Some(b)) = (from, to) {
            if a > b {
                return Err("Start date is after end date".into());
            }
        }
        Ok((from, to))
    }

    pub fn matching(&self, mode: DownloadMode) -> Result<impl Iterator<Item = &MediaItem> + '_, String> {
        let (from, to) = match mode {
            DownloadMode::All => self.date_range()?,
            DownloadMode::Selected => (None, None),
        };
        Ok(self
            .view
            .iter()
            .map(move |&i| &self.items[i])
            .filter(move |x| match mode {
                DownloadMode::All => true,
                DownloadMode::Selected => self.selected.contains(&x.id),
            })
            .filter(move |x| from.map(|d| x.added >= d).unwrap_or(true) && to.map(|d| x.added <= d).unwrap_or(true)))
    }

    pub fn download_set(&self, mode: DownloadMode) -> Result<Vec<MediaItem>, String> {
        Ok(self.matching(mode)?.cloned().collect())
    }

    pub fn start_download(&mut self, mode: DownloadMode) {
        if self.busy() {
            return;
        }
        let items = match self.download_set(mode) {
            Ok(items) => items,
            Err(e) => {
                self.notice = Notice::error(e);
                return;
            }
        };
        if items.is_empty() {
            self.notice = Notice::info("No files match the current filters");
            return;
        }
        let folder = self.folder.trim();
        if folder.is_empty() {
            self.notice = Notice::error("Choose a download folder");
            return;
        }
        let folder = PathBuf::from(folder);
        let flag = Arc::new(AtomicBool::new(false));
        self.cancel = Some(flag.clone());
        self.job = Job::Downloading;
        self.progress = Some((0, items.len()));
        self.notice = Notice::info(format!("Queued: {}", items.len()));
        self.save_prefs();
        let (client, bus) = (self.client.clone(), self.bus.clone());
        self.rt.spawn(download::run(client, items, folder, flag, bus));
    }

    pub fn stop_download(&mut self) {
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::Relaxed);
            self.notice = Notice::info("Stopping…");
        }
    }

    pub fn pick_folder(&self) {
        let start = PathBuf::from(self.folder.trim());
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new();
            if start.is_dir() {
                dialog = dialog.set_directory(&start);
            }
            if let Some(path) = dialog.pick_folder() {
                bus.send(UiMsg::Folder(path.display().to_string()));
            }
        });
    }

    pub fn request_preview(&mut self, id: &str, url: &str) {
        if url.is_empty() || self.loading >= 8 || self.previews.contains_key(id) {
            return;
        }
        self.previews.insert(id.to_string(), Preview::Loading);
        self.loading += 1;
        let (client, bus, id) = (self.client.clone(), self.bus.clone(), id.to_string());
        let url = url.to_string();
        self.rt.spawn(async move {
            match api::fetch_preview(&client, &url).await {
                Ok(image) => bus.send(UiMsg::Preview(id, image)),
                Err(_) => bus.send(UiMsg::PreviewFailed(id)),
            }
        });
    }

    pub fn evict_previews(&mut self, visible: &HashSet<String>) {
        if self.previews.len() > 600 {
            self.previews.retain(|id, p| matches!(p, Preview::Loading) || visible.contains(id));
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                UiMsg::Session(session) => {
                    let _ = store::save_session(&self.paths.session, &session);
                    self.session = Some(session);
                }
                UiMsg::LoggedIn(session) => {
                    let saved = store::save_session(&self.paths.session, &session);
                    self.handle = session.handle.clone();
                    self.notice = match saved {
                        Ok(()) => Notice::success(format!("Signed in as @{}", session.handle)),
                        Err(e) => Notice::error(format!("Signed in, but the session could not be saved: {e}")),
                    };
                    self.session = Some(session);
                    self.password.clear();
                    self.job = Job::Idle;
                    self.load_cache();
                    if self.items.is_empty() {
                        self.fetch();
                    }
                }
                UiMsg::SessionLost(text) => {
                    self.session = None;
                    store::delete_session(&self.paths.session);
                    self.job = Job::Idle;
                    self.notice = Notice::error(text);
                }
                UiMsg::FetchProgress(text) => self.notice = Notice::info(text),
                UiMsg::Items(source, items) => {
                    self.job = Job::Idle;
                    if source == self.source {
                        self.notice = Notice::success(format!("Media files found: {}", items.len()));
                        self.items = items;
                        self.from_cache = false;
                        self.selected.clear();
                        self.view_dirty = true;
                        self.previews.retain(|_, p| !matches!(p, Preview::Failed));
                    }
                }
                UiMsg::Preview(id, image) => {
                    self.loading = self.loading.saturating_sub(1);
                    let texture = ctx.load_texture(format!("preview-{id}"), image, egui::TextureOptions::LINEAR);
                    self.previews.insert(id, Preview::Ready(texture));
                }
                UiMsg::PreviewFailed(id) => {
                    self.loading = self.loading.saturating_sub(1);
                    self.previews.insert(id, Preview::Failed);
                }
                UiMsg::DownloadProgress { done, total, label } => {
                    self.progress = Some((done, total));
                    self.notice = Notice::info(format!("Downloading {done} of {total}: {label}"));
                }
                UiMsg::Finished(notice) => {
                    self.job = Job::Idle;
                    self.progress = None;
                    self.cancel = None;
                    self.notice = notice;
                }
                UiMsg::Failed(text) => {
                    self.job = Job::Idle;
                    self.progress = None;
                    self.notice = Notice::error(text);
                }
                UiMsg::Folder(path) => {
                    self.folder = path;
                    self.save_prefs();
                }
            }
        }
    }
}
