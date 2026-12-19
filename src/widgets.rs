use crate::{
    icons::Icon,
    theme::{medium, palette, with_alpha},
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, Response, Rounding,
    Sense, Stroke, TextEdit, Ui, UiBuilder,
};

fn state_alpha(ui: &Ui, resp: &Response, enabled: bool) -> f32 {
    if !enabled {
        return 0.0;
    }
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.1);
    if resp.is_pointer_button_down_on() {
        0.10
    } else if resp.has_focus() {
        0.10
    } else {
        0.08 * hover
    }
}

fn focus_ring(ui: &Ui, resp: &Response, rect: Rect, rounding: f32) {
    if resp.has_focus() {
        let p = palette(ui.ctx());
        ui.painter().rect_stroke(
            rect.expand(2.0),
            Rounding::same(rounding + 2.0),
            Stroke::new(2.0_f32, p.primary),
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Filled,
    Tonal,
    Outlined,
    Text,
}

pub struct Btn<'a> {
    kind: BtnKind,
    label: &'a str,
    icon: Option<Icon>,
    enabled: bool,
    full: bool,
}

impl<'a> Btn<'a> {
    pub fn new(kind: BtnKind, label: &'a str) -> Self {
        Self {
            kind,
            label,
            icon: None,
            enabled: true,
            full: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let (container, content, outline) = if self.enabled {
            match self.kind {
                BtnKind::Filled => (Some(p.primary), p.on_primary, None),
                BtnKind::Tonal => (Some(p.secondary_container), p.on_secondary_container, None),
                BtnKind::Outlined => (None, p.primary, Some(p.outline)),
                BtnKind::Text => (None, p.primary, None),
            }
        } else {
            let faded = with_alpha(p.on_surface, 0.38);
            match self.kind {
                BtnKind::Filled | BtnKind::Tonal => {
                    (Some(with_alpha(p.on_surface, 0.12)), faded, None)
                }
                BtnKind::Outlined => (None, faded, Some(with_alpha(p.on_surface, 0.12))),
                BtnKind::Text => (None, faded, None),
            }
        };
        let galley = ui.painter().layout_no_wrap(
            self.label.to_string(),
            FontId::new(14.0, medium()),
            content,
        );
        let icon_w = if self.icon.is_some() { 26.0 } else { 0.0 };
        let pad_left = if self.icon.is_some() { 16.0 } else { 24.0 };
        let natural = pad_left + icon_w + galley.size().x + 24.0;
        let width = if self.full {
            ui.available_width()
        } else {
            natural.max(64.0)
        };
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 40.0), sense);
        if ui.is_rect_visible(rect) {
            let round = Rounding::same(20.0);
            if let Some(fill) = container {
                ui.painter().rect_filled(rect, round, fill);
            }
            let alpha = state_alpha(ui, &resp, self.enabled);
            if alpha > 0.001 {
                ui.painter()
                    .rect_filled(rect, round, with_alpha(content, alpha));
            }
            if let Some(color) = outline {
                ui.painter()
                    .rect_stroke(rect.shrink(0.5), round, Stroke::new(1.0_f32, color));
            }
            let content_w = icon_w + galley.size().x;
            let mut x = if self.full {
                rect.center().x - content_w / 2.0
            } else {
                rect.left() + pad_left
            };
            let cy = rect.center().y;
            if let Some(icon) = self.icon {
                icon.paint(
                    ui,
                    Rect::from_center_size(pos2(x + 9.0, cy), vec2(18.0, 18.0)),
                    content,
                );
                x += 26.0;
            }
            ui.painter()
                .galley(pos2(x, cy - galley.size().y / 2.0), galley, content);
            focus_ring(ui, &resp, rect, 20.0);
        }
        if self.enabled {
            resp.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

pub struct IconBtn<'a> {
    icon: Icon,
    tooltip: &'a str,
    selected: bool,
    enabled: bool,
}

impl<'a> IconBtn<'a> {
    pub fn new(icon: Icon, tooltip: &'a str) -> Self {
        Self {
            icon,
            tooltip,
            selected: false,
            enabled: true,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        self.show_at(ui, rect)
    }

    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> Response {
        let p = palette(ui.ctx());
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let id = ui.id().with((
            "icon-btn",
            self.tooltip,
            rect.min.x as i32,
            rect.min.y as i32,
        ));
        let resp = ui.interact(rect, id, sense);
        let color = if !self.enabled {
            with_alpha(p.on_surface, 0.38)
        } else if self.selected {
            p.primary
        } else {
            p.on_surface_variant
        };
        if ui.is_rect_visible(rect) {
            let circle = Rect::from_center_size(rect.center(), vec2(40.0, 40.0));
            if self.selected && self.enabled {
                ui.painter()
                    .circle_filled(circle.center(), 20.0, with_alpha(p.primary, 0.12));
            }
            let alpha = state_alpha(ui, &resp, self.enabled);
            if alpha > 0.001 {
                ui.painter()
                    .circle_filled(circle.center(), 20.0, with_alpha(color, alpha));
            }
            self.icon.paint(
                ui,
                Rect::from_center_size(rect.center(), vec2(24.0, 24.0)),
                color,
            );
            focus_ring(ui, &resp, circle, 20.0);
        }
        let resp = if self.enabled {
            resp.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            resp
        };
        if self.tooltip.is_empty() {
            resp
        } else {
            resp.on_hover_text(self.tooltip)
        }
    }
}

pub fn segmented(ui: &mut Ui, options: &[&str], selected: &mut usize, enabled: bool) -> bool {
    let p = palette(ui.ctx());
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
    let each = width / options.len() as f32;
    let mut changed = false;
    let last = options.len() - 1;
    for (i, label) in options.iter().enumerate() {
        let seg = Rect::from_min_size(
            pos2(rect.left() + each * i as f32, rect.top()),
            vec2(each, 40.0),
        );
        let resp = ui.interact(
            seg,
            ui.id().with(("segment", i)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let is_selected = *selected == i;
        let rounding = Rounding {
            nw: if i == 0 { 20.0 } else { 0.0 },
            sw: if i == 0 { 20.0 } else { 0.0 },
            ne: if i == last { 20.0 } else { 0.0 },
            se: if i == last { 20.0 } else { 0.0 },
        };
        let content = if !enabled {
            with_alpha(p.on_surface, 0.38)
        } else if is_selected {
            p.on_secondary_container
        } else {
            p.on_surface
        };
        if is_selected {
            ui.painter().rect_filled(
                seg,
                rounding,
                if enabled {
                    p.secondary_container
                } else {
                    with_alpha(p.on_surface, 0.12)
                },
            );
        }
        let alpha = state_alpha(ui, &resp, enabled);
        if alpha > 0.001 {
            ui.painter()
                .rect_filled(seg, rounding, with_alpha(content, alpha));
        }
        let galley =
            ui.painter()
                .layout_no_wrap((*label).to_string(), FontId::new(14.0, medium()), content);
        let lead = if is_selected { 26.0 } else { 0.0 };
        let total = lead + galley.size().x;
        let mut x = seg.center().x - total / 2.0;
        if is_selected {
            Icon::Check.paint(
                ui,
                Rect::from_center_size(pos2(x + 9.0, seg.center().y), vec2(18.0, 18.0)),
                content,
            );
            x += 26.0;
        }
        ui.painter().galley(
            pos2(x, seg.center().y - galley.size().y / 2.0),
            galley,
            content,
        );
        if i > 0 {
            ui.painter().line_segment(
                [pos2(seg.left(), seg.top()), pos2(seg.left(), seg.bottom())],
                Stroke::new(
                    1.0_f32,
                    if enabled {
                        p.outline
                    } else {
                        with_alpha(p.on_surface, 0.12)
                    },
                ),
            );
        }
        if enabled && resp.clicked() && !is_selected {
            *selected = i;
            changed = true;
        }
        if enabled {
            resp.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    ui.painter().rect_stroke(
        rect.shrink(0.5),
        Rounding::same(20.0),
        Stroke::new(
            1.0_f32,
            if enabled {
                p.outline
            } else {
                with_alpha(p.on_surface, 0.12)
            },
        ),
    );
    changed
}

pub fn filter_chip(ui: &mut Ui, label: &str, icon: Icon, selected: bool) -> Response {
    let p = palette(ui.ctx());
    let content = if selected {
        p.on_secondary_container
    } else {
        p.on_surface_variant
    };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_string(), FontId::new(14.0, medium()), content);
    let width = 8.0 + 18.0 + 8.0 + galley.size().x + 12.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let round = Rounding::same(8.0);
        if selected {
            ui.painter().rect_filled(rect, round, p.secondary_container);
        } else {
            ui.painter()
                .rect_stroke(rect.shrink(0.5), round, Stroke::new(1.0_f32, p.outline));
        }
        let alpha = state_alpha(ui, &resp, true);
        if alpha > 0.001 {
            ui.painter()
                .rect_filled(rect, round, with_alpha(content, alpha));
        }
        let cy = rect.center().y;
        let glyph = if selected { Icon::Check } else { icon };
        glyph.paint(
            ui,
            Rect::from_center_size(pos2(rect.left() + 17.0, cy), vec2(18.0, 18.0)),
            content,
        );
        ui.painter().galley(
            pos2(rect.left() + 34.0, cy - galley.size().y / 2.0),
            galley,
            content,
        );
        focus_ring(ui, &resp, rect, 8.0);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn switch(ui: &mut Ui, value: &mut bool) -> Response {
    let p = palette(ui.ctx());
    let (rect, mut resp) = ui.allocate_exact_size(vec2(52.0, 32.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("switch"), *value, 0.15);
    if ui.is_rect_visible(rect) {
        let track = Rounding::same(16.0);
        let mix = |a: Color32, b: Color32| a.lerp_to_gamma(b, t);
        ui.painter()
            .rect_filled(rect, track, mix(p.surface_highest, p.primary));
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            track,
            Stroke::new(2.0_f32, mix(p.outline, p.primary)),
        );
        let radius = 8.0
            + 4.0 * t
            + if resp.is_pointer_button_down_on() {
                2.0
            } else {
                0.0
            };
        let x = egui::lerp((rect.left() + 16.0)..=(rect.right() - 16.0), t);
        let center = pos2(x, rect.center().y);
        if resp.hovered() {
            ui.painter().circle_filled(
                center,
                20.0,
                with_alpha(mix(p.on_surface, p.primary), 0.08),
            );
        }
        ui.painter()
            .circle_filled(center, radius, mix(p.outline, p.on_primary));
        if t > 0.05 {
            Icon::Check.paint(
                ui,
                Rect::from_center_size(center, vec2(16.0, 16.0)),
                with_alpha(p.on_primary_container, t),
            );
        }
        focus_ring(ui, &resp, rect, 16.0);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn linear_progress(ui: &mut Ui, fraction: Option<f32>) {
    let p = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let round = Rounding::same(2.0);
    ui.painter().rect_filled(rect, round, p.secondary_container);
    match fraction {
        Some(f) => {
            let w = rect.width() * f.clamp(0.0, 1.0);
            if w > 0.5 {
                ui.painter().rect_filled(
                    Rect::from_min_size(rect.min, vec2(w, 4.0)),
                    round,
                    p.primary,
                );
            }
        }
        None => {
            let time = ui.input(|i| i.time) as f32;
            let phase = (time * 0.9).fract();
            let bar = rect.width() * 0.35;
            let x = egui::lerp((rect.left() - bar)..=rect.right(), phase);
            let bar_rect = Rect::from_min_max(
                pos2(x.max(rect.left()), rect.top()),
                pos2((x + bar).min(rect.right()), rect.bottom()),
            );
            if bar_rect.width() > 0.0 {
                ui.painter().rect_filled(bar_rect, round, p.primary);
            }
            ui.ctx().request_repaint();
        }
    }
}

pub fn avatar(ui: &mut Ui, letter: &str, size: f32) {
    let p = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), size / 2.0, p.primary_container);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter.to_uppercase(),
        FontId::new(size * 0.5, medium()),
        p.on_primary_container,
    );
}

pub fn card<R>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(16.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, icon: Icon, title: &str) {
    let p = palette(ui.ctx());
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
        icon.paint(ui, rect, p.primary);
        ui.label(
            egui::RichText::new(title)
                .font(FontId::new(16.0, medium()))
                .color(p.on_surface),
        );
    });
}

pub fn caption(ui: &mut Ui, text: &str) {
    let p = palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .size(12.0)
            .color(p.on_surface_variant),
    );
}

pub fn body(ui: &mut Ui, text: &str) {
    let p = palette(ui.ctx());
    ui.label(egui::RichText::new(text).size(14.0).color(p.on_surface));
}

pub struct Field<'a> {
    label: &'a str,
    text: &'a mut String,
    leading: Option<Icon>,
    trailing: Option<(Icon, &'a str)>,
    password: bool,
    placeholder: &'a str,
    supporting: &'a str,
    error: bool,
    background: Color32,
    width: Option<f32>,
}

pub struct FieldOutput {
    pub response: Response,
    pub trailing_clicked: bool,
}

impl<'a> Field<'a> {
    pub fn new(label: &'a str, text: &'a mut String, background: Color32) -> Self {
        Self {
            label,
            text,
            leading: None,
            trailing: None,
            password: false,
            placeholder: "",
            supporting: "",
            error: false,
            background,
            width: None,
        }
    }

    pub fn leading(mut self, icon: Icon) -> Self {
        self.leading = Some(icon);
        self
    }

    pub fn trailing(mut self, icon: Icon, tooltip: &'a str) -> Self {
        self.trailing = Some((icon, tooltip));
        self
    }

    pub fn password(mut self, hidden: bool) -> Self {
        self.password = hidden;
        self
    }

    pub fn placeholder(mut self, text: &'a str) -> Self {
        self.placeholder = text;
        self
    }

    pub fn supporting(mut self, text: &'a str) -> Self {
        self.supporting = text;
        self
    }

    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn show(self, ui: &mut Ui) -> FieldOutput {
        let Field {
            label,
            text,
            leading,
            trailing,
            password,
            placeholder,
            supporting,
            error,
            background,
            width,
        } = self;
        let p = palette(ui.ctx());
        let width = width.unwrap_or_else(|| ui.available_width());
        let (rect, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
        let field_id = ui.id().with(("field", label));
        let edit_id = field_id.with("edit");

        let left = rect.left() + 16.0 + if leading.is_some() { 36.0 } else { 0.0 };
        let right = rect.right() - if trailing.is_some() { 52.0 } else { 16.0 };
        let edit_rect = Rect::from_min_max(
            pos2(left, rect.top()),
            pos2(right.max(left + 20.0), rect.bottom()),
        );

        let body_resp = ui.interact(rect, field_id, Sense::click());
        if body_resp.clicked() {
            ui.memory_mut(|m| m.request_focus(edit_id));
        }
        if body_resp.hovered() {
            ui.output_mut(|o| o.cursor_icon = CursorIcon::Text);
        }

        let was_focused = ui.memory(|m| m.has_focus(edit_id));
        let hint = if was_focused || !text.is_empty() {
            placeholder
        } else {
            ""
        };
        let edit = TextEdit::singleline(&mut *text)
            .id(edit_id)
            .frame(false)
            .margin(egui::Margin::ZERO)
            .password(password)
            .hint_text(egui::RichText::new(hint).color(with_alpha(p.on_surface_variant, 0.7)))
            .text_color(p.on_surface)
            .font(FontId::new(16.0, egui::FontFamily::Proportional))
            .desired_width(edit_rect.width())
            .vertical_align(Align::Center);
        let response = ui
            .allocate_new_ui(
                UiBuilder::new()
                    .max_rect(edit_rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| ui.add_sized(edit_rect.size(), edit),
            )
            .inner;

        let focused = response.has_focus();
        let floated = focused || !text.is_empty();
        let t = ui
            .ctx()
            .animate_bool_with_time(field_id.with("float"), floated, 0.12);

        let hovered = body_resp.hovered() || response.hovered();
        let (outline_color, outline_width) = if error {
            (p.error, if focused { 2.0 } else { 1.0 })
        } else if focused {
            (p.primary, 2.0)
        } else if hovered {
            (p.on_surface, 1.0)
        } else {
            (p.outline, 1.0)
        };
        let label_color = if error {
            p.error
        } else if focused {
            p.primary
        } else {
            p.on_surface_variant
        };

        ui.painter().rect_stroke(
            rect.shrink(outline_width / 2.0),
            Rounding::same(4.0),
            Stroke::new(outline_width, outline_color),
        );

        let label_size = egui::lerp(16.0..=12.0, t);
        let label_x = egui::lerp(left..=(rect.left() + 16.0), t);
        let label_y = egui::lerp(rect.center().y..=rect.top(), t);
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            FontId::new(label_size, egui::FontFamily::Proportional),
            label_color,
        );
        let label_rect = Rect::from_min_size(
            pos2(label_x, label_y - galley.size().y / 2.0),
            galley.size(),
        );
        if t > 0.02 {
            ui.painter().rect_filled(
                label_rect.expand2(vec2(4.0, 0.0)),
                Rounding::ZERO,
                background,
            );
        }
        ui.painter().galley(label_rect.min, galley, label_color);

        if let Some(icon) = leading {
            let color = if error { p.error } else { p.on_surface_variant };
            icon.paint(
                ui,
                Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(24.0, 24.0)),
                color,
            );
        }

        let mut trailing_clicked = false;
        if let Some((icon, tooltip)) = trailing {
            let tr = Rect::from_center_size(
                pos2(rect.right() - 28.0, rect.center().y),
                vec2(40.0, 40.0),
            );
            trailing_clicked = IconBtn::new(icon, tooltip).show_at(ui, tr).clicked();
        }

        if !supporting.is_empty() {
            let color = if error { p.error } else { p.on_surface_variant };
            ui.add_space(-4.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new(supporting).size(12.0).color(color));
            });
        }

        FieldOutput {
            response,
            trailing_clicked,
        }
    }
}

pub fn menu_swatch(ui: &mut Ui, color: Color32, selected: bool, tooltip: &str) -> Response {
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let center = rect.center();
    if resp.hovered() {
        ui.painter()
            .circle_filled(center, 20.0, with_alpha(p.on_surface, 0.08));
    }
    ui.painter().circle_filled(center, 14.0, color);
    if selected {
        ui.painter()
            .circle_stroke(center, 18.0, Stroke::new(2.0_f32, p.primary));
        Icon::Check.paint(
            ui,
            Rect::from_center_size(center, vec2(16.0, 16.0)),
            Color32::WHITE,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}
