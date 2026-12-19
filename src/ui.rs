use crate::{
    app::{App, DownloadMode, Job, Preview},
    icons::Icon,
    model::{KindFilter, NoticeKind, Source},
    theme::{medium, with_alpha, ACCENTS},
    widgets::{
        body, caption, card, filter_chip, linear_progress, menu_swatch, section_title, segmented,
        switch, Btn, BtnKind, Field, IconBtn,
    },
};
use eframe::egui::{
    self, load::SizedTexture, pos2, vec2, Align, Align2, Color32, FontId, Key, Layout, Margin,
    Rect, RichText, Rounding, ScrollArea, Sense, Stroke, Ui,
};
use std::collections::HashSet;

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        if self.view_dirty {
            self.rebuild_view();
        }
        self.top_bar(ctx);
        self.status_bar(ctx);
        if self.session.is_some() {
            self.side_panel(ctx);
        }
        let p = self.palette;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.surface).inner_margin(Margin {
                left: 8.0,
                right: 16.0,
                top: 4.0,
                bottom: 8.0,
            }))
            .show(ctx, |ui| {
                if self.session.is_some() {
                    self.gallery(ui);
                } else {
                    self.login_screen(ui);
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_prefs();
    }
}

impl App {
    fn top_bar(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        egui::TopBottomPanel::top("top_bar")
            .exact_height(72.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .inner_margin(Margin::symmetric(20.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(12.0), p.primary_container);
                    Icon::Logo.paint(
                        ui,
                        Rect::from_center_size(rect.center(), vec2(24.0, 24.0)),
                        p.on_primary_container,
                    );
                    ui.add_space(4.0);
                    let title = ui.painter().layout_no_wrap(
                        "Bluesky Saver".to_string(),
                        FontId::new(22.0, medium()),
                        p.on_surface,
                    );
                    let subtitle = ui.painter().layout_no_wrap(
                        "Photo and video archive".to_string(),
                        FontId::new(12.0, egui::FontFamily::Proportional),
                        p.on_surface_variant,
                    );
                    let block_h = title.size().y + subtitle.size().y;
                    let block_w = title.size().x.max(subtitle.size().x);
                    let (block, _) = ui.allocate_exact_size(vec2(block_w, 40.0), Sense::hover());
                    let text_top = block.center().y - block_h / 2.0;
                    let subtitle_top = text_top + title.size().y;
                    ui.painter()
                        .galley(pos2(block.left(), text_top), title, p.on_surface);
                    ui.painter().galley(
                        pos2(block.left(), subtitle_top),
                        subtitle,
                        p.on_surface_variant,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.theme_menu(ui);
                        if let Some(handle) = self.session.as_ref().map(|s| s.handle.clone()) {
                            let idle = !self.busy();
                            if IconBtn::new(Icon::Logout, "Sign out")
                                .enabled(idle)
                                .show(ui)
                                .clicked()
                            {
                                self.logout();
                            }
                            account_chip(ui, &handle, &self.palette);
                        }
                    });
                });
            });
    }

    fn theme_menu(&mut self, ui: &mut Ui) {
        let resp = IconBtn::new(Icon::Palette, "Theme and color").show(ui);
        let popup_id = egui::Id::new("theme_popup");
        if resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        let ctx = ui.ctx().clone();
        let (p, swatches) = (self.palette, self.swatches);
        let (mut dark, mut accent) = (self.dark, self.accent);
        egui::popup::popup_below_widget(
            ui,
            popup_id,
            &resp,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(280.0);
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Mode")
                        .font(FontId::new(14.0, medium()))
                        .color(p.on_surface),
                );
                ui.horizontal(|ui| {
                    if filter_chip(ui, "Light", Icon::LightMode, !dark).clicked() {
                        dark = false;
                    }
                    if filter_chip(ui, "Dark", Icon::DarkMode, dark).clicked() {
                        dark = true;
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Accent color")
                        .font(FontId::new(14.0, medium()))
                        .color(p.on_surface),
                );
                ui.horizontal_wrapped(|ui| {
                    for (i, (name, _)) in ACCENTS.iter().enumerate() {
                        if menu_swatch(ui, swatches[i], accent == i, name).clicked() {
                            accent = i;
                        }
                    }
                });
                ui.add_space(4.0);
            },
        );
        self.set_theme(&ctx, dark, accent);
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let busy = self.busy();
        let (fill, ink, icon) = if busy {
            (p.surface_high, p.on_surface, Icon::Info)
        } else {
            match self.notice.kind {
                NoticeKind::Info => (p.surface_high, p.on_surface, Icon::Info),
                NoticeKind::Success => (
                    p.success_container,
                    p.on_success_container,
                    Icon::CheckCircle,
                ),
                NoticeKind::Error => (p.error_container, p.on_error_container, Icon::Error),
            }
        };
        let text = self.notice.text.clone();
        let downloading = self.job == Job::Downloading;
        let fraction = self
            .progress
            .filter(|(_, total)| *total > 0)
            .map(|(done, total)| done as f32 / total as f32);
        let mut stop = false;
        egui::TopBottomPanel::bottom("status_bar")
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(p.surface).inner_margin(Margin {
                left: 16.0,
                right: 16.0,
                top: 4.0,
                bottom: 12.0,
            }))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(fill)
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(16.0, 8.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.set_min_height(40.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if downloading
                                    && Btn::new(BtnKind::Text, "Stop")
                                        .icon(Icon::Stop)
                                        .show(ui)
                                        .clicked()
                                {
                                    stop = true;
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    let (rect, _) =
                                        ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                                    icon.paint(ui, rect, ink);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&text).size(14.0).color(ink),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        });
                        if busy {
                            ui.add_space(4.0);
                            linear_progress(ui, if downloading { fraction } else { None });
                        }
                    });
            });
        if stop {
            self.stop_download();
        }
    }

    fn side_panel(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        egui::SidePanel::left("side_panel")
            .exact_width(352.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(p.surface).inner_margin(Margin {
                left: 16.0,
                right: 8.0,
                top: 4.0,
                bottom: 8.0,
            }))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        self.source_card(ui);
                        self.filter_card(ui);
                        self.download_card(ui);
                        ui.add_space(4.0);
                    });
            });
    }

    fn source_card(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let idle = !self.busy();
        card(ui, p.surface_low, |ui| {
            section_title(ui, Icon::CloudDownload, "Source");
            ui.add_space(4.0);
            let mut index = if self.source == Source::Bookmarks {
                0
            } else {
                1
            };
            if segmented(ui, &["Bookmarks", "Likes"], &mut index, idle) {
                self.source = if index == 0 {
                    Source::Bookmarks
                } else {
                    Source::Likes
                };
                self.load_cache();
            }
            ui.add_space(4.0);
            if Btn::new(BtnKind::Tonal, "Load list")
                .icon(Icon::Refresh)
                .enabled(idle)
                .full_width()
                .show(ui)
                .clicked()
            {
                self.fetch();
            }
            let summary = if self.items.is_empty() {
                "The list is empty. Press “Load list”".to_string()
            } else if self.from_cache {
                format!("{} media files · saved list", self.items.len())
            } else {
                format!("{} media files · list refreshed", self.items.len())
            };
            caption(ui, &summary);
        });
    }

    fn filter_card(&mut self, ui: &mut Ui) {
        let p = self.palette;
        card(ui, p.surface_low, |ui| {
            section_title(ui, Icon::Tune, "Filters");
            ui.add_space(4.0);
            caption(ui, "Media type");
            ui.horizontal_wrapped(|ui| {
                for (filter, label, icon) in [
                    (KindFilter::All, "All", Icon::SelectAll),
                    (KindFilter::Images, "Photos", Icon::Image),
                    (KindFilter::Videos, "Videos", Icon::Videocam),
                ] {
                    if filter_chip(ui, label, icon, self.kind_filter == filter).clicked() {
                        self.kind_filter = filter;
                        self.view_dirty = true;
                    }
                }
            });
            ui.add_space(4.0);
            caption(ui, "Sort by date added");
            ui.horizontal_wrapped(|ui| {
                for (newest, label) in [(true, "Newest first"), (false, "Oldest first")] {
                    if filter_chip(ui, label, Icon::Sort, self.newest_first == newest).clicked() {
                        self.newest_first = newest;
                        self.view_dirty = true;
                    }
                }
            });
        });
    }

    fn download_card(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let idle = !self.busy();
        card(ui, p.surface_low, |ui| {
            section_title(ui, Icon::Download, "Download");
            ui.add_space(8.0);
            let out = Field::new("Folder", &mut self.folder, p.surface_low)
                .trailing(Icon::FolderOpen, "Choose folder")
                .show(ui);
            if out.trailing_clicked {
                self.pick_folder();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    body(ui, "Limit date range");
                    caption(ui, "by date added");
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    switch(ui, &mut self.limit_dates);
                });
            });
            let mut range_error = None;
            if self.limit_dates {
                let from_bad = crate::app::parse_date(&self.date_from, false).is_err();
                let to_bad = crate::app::parse_date(&self.date_to, true).is_err();
                ui.add_space(4.0);
                ui.columns(2, |cols| {
                    Field::new("From", &mut self.date_from, p.surface_low)
                        .placeholder("YYYY-MM-DD")
                        .error(from_bad)
                        .supporting(if from_bad { "YYYY-MM-DD" } else { "" })
                        .show(&mut cols[0]);
                    Field::new("To", &mut self.date_to, p.surface_low)
                        .placeholder("YYYY-MM-DD")
                        .error(to_bad)
                        .supporting(if to_bad { "YYYY-MM-DD" } else { "" })
                        .show(&mut cols[1]);
                });
                if !from_bad && !to_bad {
                    range_error = self.date_range().err();
                }
                if let Some(e) = &range_error {
                    ui.label(RichText::new(e).size(12.0).color(p.error));
                }
            }
            ui.add_space(4.0);
            let count_all = self
                .matching(DownloadMode::All)
                .map(|it| it.count())
                .unwrap_or(0);
            let count_selected = self
                .matching(DownloadMode::Selected)
                .map(|it| it.count())
                .unwrap_or(0);
            let all_label = format!("Download all · {count_all}");
            if Btn::new(BtnKind::Filled, &all_label)
                .icon(Icon::Download)
                .enabled(idle && count_all > 0)
                .full_width()
                .show(ui)
                .clicked()
            {
                self.start_download(DownloadMode::All);
            }
            let selected_label = format!("Download selected · {count_selected}");
            if Btn::new(BtnKind::Tonal, &selected_label)
                .icon(Icon::Check)
                .enabled(idle && count_selected > 0)
                .full_width()
                .show(ui)
                .clicked()
            {
                self.start_download(DownloadMode::Selected);
            }
            caption(ui, "Files already in the folder are skipped");
        });
    }

    fn gallery(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let avail = ui.available_size();
        egui::Frame::none()
            .fill(p.surface_low)
            .rounding(Rounding::same(16.0))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_size(vec2((avail.x - 24.0).max(0.0), (avail.y - 24.0).max(0.0)));
                self.gallery_toolbar(ui);
                ui.add_space(8.0);
                if self.view.is_empty() {
                    self.empty_state(ui);
                } else {
                    self.grid(ui);
                }
            });
    }

    fn gallery_toolbar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            ui.add_space(4.0);
            ui.label(
                RichText::new(self.source.label())
                    .font(FontId::new(20.0, medium()))
                    .color(p.on_surface),
            );
            ui.label(
                RichText::new(format!("{} files", self.view.len()))
                    .size(14.0)
                    .color(p.on_surface_variant),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if Btn::new(BtnKind::Text, "Select all")
                    .icon(Icon::SelectAll)
                    .enabled(!self.view.is_empty())
                    .show(ui)
                    .clicked()
                {
                    self.selected = self
                        .view
                        .iter()
                        .map(|&i| self.items[i].id.clone())
                        .collect();
                }
                if !self.selected.is_empty() {
                    if Btn::new(BtnKind::Text, "Clear")
                        .icon(Icon::Close)
                        .show(ui)
                        .clicked()
                    {
                        self.selected.clear();
                    }
                    let label = format!("Selected: {}", self.selected.len());
                    let galley = ui.painter().layout_no_wrap(
                        label,
                        FontId::new(14.0, medium()),
                        p.on_primary_container,
                    );
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(galley.size().x + 24.0, 32.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(16.0), p.primary_container);
                    ui.painter().galley(
                        pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
                        galley,
                        p.on_primary_container,
                    );
                }
            });
        });
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let idle = !self.busy();
        let nothing_loaded = self.items.is_empty();
        let top = ((ui.available_height() - 260.0) / 2.0).max(16.0);
        ui.vertical_centered(|ui| {
            ui.add_space(top);
            let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            Icon::Logo.paint(ui, rect, with_alpha(p.on_surface_variant, 0.55));
            ui.add_space(8.0);
            ui.label(
                RichText::new(if nothing_loaded {
                    "Nothing here yet"
                } else {
                    "Nothing found"
                })
                .font(FontId::new(22.0, medium()))
                .color(p.on_surface),
            );
            ui.label(
                RichText::new(if nothing_loaded {
                    "Load your bookmarks or likes to see photos and videos"
                } else {
                    "Try another media type filter"
                })
                .size(14.0)
                .color(p.on_surface_variant),
            );
            if nothing_loaded {
                ui.add_space(12.0);
                if Btn::new(BtnKind::Filled, "Load list")
                    .icon(Icon::Refresh)
                    .enabled(idle)
                    .show(ui)
                    .clicked()
                {
                    self.fetch();
                }
            }
        });
    }

    fn grid(&mut self, ui: &mut Ui) {
        let gap = 8.0;
        let width = ui.available_width();
        let cols = (((width + gap) / (124.0 + gap)).floor() as usize).max(1);
        let tile = ((width - gap * (cols as f32 - 1.0)) / cols as f32)
            .floor()
            .max(64.0);
        let total = self.view.len();
        let rows = total.div_ceil(cols);
        let mut visible: HashSet<String> = HashSet::new();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, tile, rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            for col in 0..cols {
                                let pos = row * cols + col;
                                if pos >= total {
                                    break;
                                }
                                self.tile(ui, pos, tile, &mut visible);
                            }
                        });
                    }
                });
        });
        self.evict_previews(&visible);
    }

    fn tile(&mut self, ui: &mut Ui, pos: usize, size: f32, visible: &mut HashSet<String>) {
        let p = self.palette;
        let index = self.view[pos];
        let (id, is_video, preview_url) = {
            let item = &self.items[index];
            (
                item.id.clone(),
                item.kind == crate::model::MediaKind::Video,
                item.preview_url.clone(),
            )
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
        let selected = self.selected.contains(&id);
        let selecting = !self.selected.is_empty();

        if ui.is_rect_visible(rect) {
            visible.insert(id.clone());
            self.request_preview(&id, &preview_url);

            let t = ui
                .ctx()
                .animate_bool_with_time(resp.id.with("selected"), selected, 0.12);
            let inset = egui::lerp(0.0..=10.0, t);
            let inner_round = egui::lerp(12.0..=8.0, t);
            ui.painter().rect_filled(
                rect,
                Rounding::same(12.0),
                p.surface_highest.lerp_to_gamma(p.primary_container, t),
            );
            let image_rect = rect.shrink(inset);

            match self.previews.get(&id) {
                Some(Preview::Ready(texture)) => {
                    let tex_size = texture.size_vec2();
                    let aspect = tex_size.x / tex_size.y;
                    let uv = if aspect > 1.0 {
                        let c = 1.0 / aspect;
                        Rect::from_min_max(pos2((1.0 - c) / 2.0, 0.0), pos2((1.0 + c) / 2.0, 1.0))
                    } else {
                        Rect::from_min_max(
                            pos2(0.0, (1.0 - aspect) / 2.0),
                            pos2(1.0, (1.0 + aspect) / 2.0),
                        )
                    };
                    egui::Image::from_texture(SizedTexture::new(texture.id(), tex_size))
                        .uv(uv)
                        .rounding(Rounding::same(inner_round))
                        .paint_at(ui, image_rect);
                }
                Some(Preview::Failed) => {
                    Icon::BrokenImage.paint(
                        ui,
                        Rect::from_center_size(rect.center(), vec2(32.0, 32.0)),
                        p.on_surface_variant,
                    );
                }
                _ => {
                    let glyph = if is_video {
                        Icon::Videocam
                    } else {
                        Icon::Image
                    };
                    Icon::paint(
                        glyph,
                        ui,
                        Rect::from_center_size(rect.center(), vec2(32.0, 32.0)),
                        with_alpha(p.on_surface_variant, 0.5),
                    );
                }
            }

            if resp.hovered() {
                ui.painter().rect_filled(
                    image_rect,
                    Rounding::same(inner_round),
                    Color32::from_black_alpha(36),
                );
            }

            let marker = pos2(rect.left() + 20.0, rect.top() + 20.0);
            if selected {
                ui.painter().circle_filled(marker, 12.0, p.primary);
                Icon::Check.paint(
                    ui,
                    Rect::from_center_size(marker, vec2(16.0, 16.0)),
                    p.on_primary,
                );
            } else if resp.hovered() || selecting {
                ui.painter()
                    .circle_filled(marker, 11.0, Color32::from_black_alpha(70));
                ui.painter().circle_stroke(
                    marker,
                    10.0,
                    Stroke::new(2.0_f32, Color32::from_white_alpha(230)),
                );
            }

            if is_video {
                let badge = pos2(rect.right() - 22.0, rect.bottom() - 22.0);
                ui.painter()
                    .circle_filled(badge, 14.0, Color32::from_black_alpha(150));
                Icon::PlayArrow.paint(
                    ui,
                    Rect::from_center_size(badge, vec2(20.0, 20.0)),
                    Color32::WHITE,
                );
            }
        }

        if resp.hovered() {
            let item = &self.items[index];
            let mut tip = format!(
                "@{}\nAdded: {}",
                item.author,
                item.added
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M")
            );
            if let Some(date) = item.post_date {
                tip.push_str(&format!(
                    "\nPosted: {}",
                    date.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
                ));
            }
            if !item.alt.is_empty() {
                let alt: String = item.alt.chars().take(160).collect();
                tip.push_str(&format!("\n{alt}"));
            }
            resp.clone().on_hover_text(tip);
            ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
        }

        if resp.clicked() {
            let shift = ui.input(|i| i.modifiers.shift);
            match (shift, self.last_clicked) {
                (true, Some(prev)) => {
                    let (a, b) = (prev.min(pos), prev.max(pos));
                    for q in a..=b {
                        let other = self.items[self.view[q]].id.clone();
                        self.selected.insert(other);
                    }
                }
                _ => {
                    if selected {
                        self.selected.remove(&id);
                    } else {
                        self.selected.insert(id);
                    }
                }
            }
            self.last_clicked = Some(pos);
        }
    }

    fn login_screen(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let can_login =
            !self.busy() && !self.handle.trim().is_empty() && !self.password.trim().is_empty();
        let top = ((ui.available_height() - 560.0) / 2.0).max(8.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(top);
                ui.allocate_ui_with_layout(vec2(432.0, 10.0), Layout::top_down(Align::Min), |ui| {
                    card(ui, p.surface_low, |ui| {
                        ui.set_width(400.0);
                        ui.vertical_centered(|ui| {
                            let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                            ui.painter().rect_filled(rect, Rounding::same(20.0), p.primary_container);
                            Icon::Logo.paint(ui, Rect::from_center_size(rect.center(), vec2(36.0, 36.0)), p.on_primary_container);
                            ui.add_space(8.0);
                            ui.label(RichText::new("Sign in to Bluesky").font(FontId::new(28.0, medium())).color(p.on_surface));
                            ui.label(
                                RichText::new("Use an App Password: Settings → Privacy and security → App passwords")
                                    .size(13.0)
                                    .color(p.on_surface_variant),
                            );
                        });
                        ui.add_space(16.0);
                        let handle = Field::new("Handle", &mut self.handle, p.surface_low)
                            .leading(Icon::Person)
                            .placeholder("name.bsky.social")
                            .show(ui);
                        ui.add_space(8.0);
                        let hidden = !self.show_password;
                        let pass = Field::new("App Password", &mut self.password, p.surface_low)
                            .leading(Icon::Key)
                            .password(hidden)
                            .trailing(
                                if hidden { Icon::Visibility } else { Icon::VisibilityOff },
                                if hidden { "Show password" } else { "Hide password" },
                            )
                            .show(ui);
                        if pass.trailing_clicked {
                            self.show_password = !self.show_password;
                        }
                        let submit = (handle.response.lost_focus() || pass.response.lost_focus())
                            && ui.input(|i| i.key_pressed(Key::Enter));
                        ui.add_space(4.0);
                        let toggle_label = if self.show_server { "Hide server settings" } else { "Custom server (PDS)" };
                        if Btn::new(BtnKind::Text, toggle_label)
                            .icon(if self.show_server { Icon::ExpandLess } else { Icon::ExpandMore })
                            .show(ui)
                            .clicked()
                        {
                            self.show_server = !self.show_server;
                        }
                        if self.show_server {
                            Field::new("Server", &mut self.server, p.surface_low)
                                .leading(Icon::Dns)
                                .placeholder("https://bsky.social")
                                .supporting("Leave empty for bsky.social")
                                .show(ui);
                        }
                        ui.add_space(8.0);
                        let clicked = Btn::new(BtnKind::Filled, "Sign in")
                            .icon(Icon::Login)
                            .enabled(can_login)
                            .full_width()
                            .show(ui)
                            .clicked();
                        if (clicked || (submit && can_login)) && can_login {
                            self.login();
                        }
                        ui.add_space(4.0);
                        caption(ui, "Only a session token is stored locally and it is never shared");
                    });
                });
            });
        });
    }
}

fn account_chip(ui: &mut Ui, handle: &str, p: &crate::theme::Palette) {
    let galley = ui.painter().layout_no_wrap(
        format!("@{handle}"),
        FontId::new(14.0, medium()),
        p.on_surface,
    );
    let (rect, _) = ui.allocate_exact_size(
        vec2(8.0 + 24.0 + 8.0 + galley.size().x + 12.0, 32.0),
        Sense::hover(),
    );
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        Rounding::same(16.0),
        Stroke::new(1.0_f32, p.outline_variant),
    );
    let center = pos2(rect.left() + 8.0 + 12.0, rect.center().y);
    ui.painter()
        .circle_filled(center, 12.0, p.primary_container);
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        handle
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        FontId::new(13.0, medium()),
        p.on_primary_container,
    );
    ui.painter().galley(
        pos2(
            rect.left() + 8.0 + 24.0 + 8.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        p.on_surface,
    );
}
