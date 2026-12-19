use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
};
use material_colors::{color::Argb, theme::ThemeBuilder};

pub const ACCENTS: [(&str, u32); 6] = [
    ("Purple", 0x6750A4),
    ("Blue", 0x1A73E8),
    ("Teal", 0x00897B),
    ("Pink", 0xD81B60),
    ("Amber", 0xF9A825),
    ("Green", 0x388E3C),
];

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub success_container: Color32,
    pub on_success_container: Color32,
    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub surface: Color32,
    pub surface_lowest: Color32,
    pub surface_low: Color32,
    pub surface_container: Color32,
    pub surface_high: Color32,
    pub surface_highest: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub scrim: Color32,
}

fn rgb(c: Argb) -> Color32 {
    Color32::from_rgb(c.red, c.green, c.blue)
}

impl Palette {
    pub fn new(accent: usize, dark: bool) -> Self {
        let seed = ACCENTS[accent.min(ACCENTS.len() - 1)].1;
        let source = Argb::new(255, (seed >> 16) as u8, (seed >> 8) as u8, seed as u8);
        let theme = ThemeBuilder::with_source(source).build();
        let s = if dark {
            &theme.schemes.dark
        } else {
            &theme.schemes.light
        };
        Self {
            dark,
            primary: rgb(s.primary),
            on_primary: rgb(s.on_primary),
            primary_container: rgb(s.primary_container),
            on_primary_container: rgb(s.on_primary_container),
            secondary_container: rgb(s.secondary_container),
            on_secondary_container: rgb(s.on_secondary_container),
            tertiary_container: rgb(s.tertiary_container),
            on_tertiary_container: rgb(s.on_tertiary_container),
            success_container: if dark {
                Color32::from_rgb(0x1B, 0x45, 0x2A)
            } else {
                Color32::from_rgb(0xC8, 0xEF, 0xCF)
            },
            on_success_container: if dark {
                Color32::from_rgb(0xBD, 0xF2, 0xC6)
            } else {
                Color32::from_rgb(0x0A, 0x2E, 0x17)
            },
            error: rgb(s.error),
            on_error: rgb(s.on_error),
            error_container: rgb(s.error_container),
            on_error_container: rgb(s.on_error_container),
            surface: rgb(s.surface),
            surface_lowest: rgb(s.surface_container_lowest),
            surface_low: rgb(s.surface_container_low),
            surface_container: rgb(s.surface_container),
            surface_high: rgb(s.surface_container_high),
            surface_highest: rgb(s.surface_container_highest),
            on_surface: rgb(s.on_surface),
            on_surface_variant: rgb(s.on_surface_variant),
            outline: rgb(s.outline),
            outline_variant: rgb(s.outline_variant),
            inverse_surface: rgb(s.inverse_surface),
            inverse_on_surface: rgb(s.inverse_on_surface),
            scrim: rgb(s.scrim),
        }
    }
}

pub fn with_alpha(color: Color32, opacity: f32) -> Color32 {
    let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn palette(ctx: &egui::Context) -> Palette {
    ctx.data(|d| d.get_temp::<Palette>(egui::Id::new("m3-palette")))
        .unwrap_or_else(|| Palette::new(0, false))
}

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "roboto".into(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/GoogleSansFlex_120pt-Regular.ttf"
        )),
    );
    fonts.font_data.insert(
        "roboto-medium".into(),
        FontData::from_static(include_bytes!(
            "../assets/fonts/GoogleSansFlex_120pt-Medium.ttf"
        )),
    );
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut regular = vec!["roboto".to_string()];
    regular.extend(fallback.iter().cloned());
    let mut strong = vec!["roboto-medium".to_string(), "roboto".to_string()];
    strong.extend(fallback);
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(medium(), strong);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("m3-palette"), *p));

    ctx.set_theme(if p.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });

    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.dark_mode = p.dark;
    v.override_text_color = None;
    v.hyperlink_color = p.primary;
    v.panel_fill = p.surface;
    v.window_fill = p.surface_high;
    v.window_stroke = Stroke::NONE;
    v.window_rounding = Rounding::same(28.0);
    v.menu_rounding = Rounding::same(12.0);
    v.extreme_bg_color = p.surface_highest;
    v.faint_bg_color = p.surface_low;
    v.code_bg_color = p.surface_highest;
    v.warn_fg_color = p.error;
    v.error_fg_color = p.error;
    v.selection.bg_fill = with_alpha(p.primary, 0.32);
    v.selection.stroke = Stroke::new(1.0_f32, p.primary);
    v.popup_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if p.dark { 110 } else { 40 }),
    };
    v.window_shadow = v.popup_shadow;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.inactive.bg_fill = p.surface_highest;
    w.inactive.weak_bg_fill = p.surface_highest;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
    w.hovered.bg_fill = p.surface_highest;
    w.hovered.weak_bg_fill = p.surface_highest;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.active.bg_fill = p.surface_highest;
    w.active.weak_bg_fill = p.surface_highest;
    w.active.bg_stroke = Stroke::NONE;
    w.active.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    w.open.bg_fill = p.surface_highest;
    w.open.weak_bg_fill = p.surface_highest;
    w.open.bg_stroke = Stroke::NONE;
    w.open.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.rounding = Rounding::same(12.0);
    }
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.interact_size = egui::vec2(40.0, 40.0);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.interaction.tooltip_delay = 0.4;
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(24.0, medium()));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(14.0, medium()));
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
    ctx.set_style(style);
}
