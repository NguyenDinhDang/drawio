use std::sync::Arc;

use drawio_core::{ColorScheme, Rgba};
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Style, Visuals};

/// Palette derived directly from draw.io's `src/main/webapp/styles/grapheditor.css`.
#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub scheme: ColorScheme,
    pub panel_bg: Color32,
    pub toolbar_bg: Color32,
    pub workspace_bg: Color32,
    pub paper_bg: Color32,
    pub border: Color32,
    pub strong_border: Color32,
    pub text: Color32,
    pub strong_text: Color32,
    pub secondary_text: Color32,
    pub faint_text: Color32,
    pub accent_bg: Color32,
    pub accent_text: Color32,
    pub field_bg: Color32,
    pub field_border: Color32,
    pub card_bg: Color32,
    pub hover_bg: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub selection: Color32,
    pub selection_fill: Color32,
    pub guide: Color32,
    pub port_idle: Color32,
    pub port_active: Color32,
    pub paper_shadow: Color32,
    pub error_text: Color32,
}

impl UiPalette {
    pub fn for_scheme(scheme: ColorScheme) -> Self {
        match scheme {
            ColorScheme::Light => Self {
                scheme,
                panel_bg: Color32::from_rgb(0xF1, 0xF3, 0xF4),
                toolbar_bg: Color32::from_rgb(0xF1, 0xF3, 0xF4),
                workspace_bg: Color32::from_rgb(0xEC, 0xEC, 0xEC),
                paper_bg: Color32::WHITE,
                border: Color32::from_rgb(0xDA, 0xDA, 0xDA),
                strong_border: Color32::from_rgb(0xB9, 0xB9, 0xBE),
                text: Color32::from_rgb(0x3F, 0x3F, 0x3F),
                strong_text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
                secondary_text: Color32::from_rgb(0x6E, 0x6E, 0x73),
                faint_text: Color32::from_rgb(0x8E, 0x8E, 0x93),
                accent_bg: Color32::from_rgb(0xE1, 0xE9, 0xF7),
                accent_text: Color32::from_rgb(0x0B, 0x57, 0xD0),
                field_bg: Color32::WHITE,
                field_border: Color32::from_rgb(0xD2, 0xD2, 0xD7),
                card_bg: Color32::WHITE,
                hover_bg: Color32::from_rgb(0xE2, 0xE2, 0xE2),
                grid_minor: Color32::from_rgba_unmultiplied(0xC8, 0xC8, 0xCE, 0x88),
                grid_major: Color32::from_rgba_unmultiplied(0xA4, 0xA8, 0xB4, 0xB0),
                selection: Color32::from_rgb(0x00, 0x71, 0xE3),
                selection_fill: Color32::from_rgba_unmultiplied(0x00, 0x71, 0xE3, 0x26),
                guide: Color32::from_rgb(0x00, 0xAA, 0x00),
                port_idle: Color32::from_rgba_unmultiplied(0x00, 0x71, 0xE3, 0xAA),
                port_active: Color32::from_rgb(0x00, 0xA8, 0x54),
                paper_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 26),
                error_text: Color32::from_rgb(0xB6, 0x26, 0x23),
            },
            ColorScheme::Dark => Self {
                scheme,
                panel_bg: Color32::from_rgb(0x1B, 0x1D, 0x1E),
                toolbar_bg: Color32::from_rgb(0x1E, 0x20, 0x22),
                workspace_bg: Color32::from_rgb(0x12, 0x12, 0x12),
                paper_bg: Color32::from_rgb(0x18, 0x18, 0x1A),
                border: Color32::from_rgb(0x33, 0x33, 0x33),
                strong_border: Color32::from_rgb(0x5A, 0x5A, 0x5E),
                text: Color32::from_rgb(0xC0, 0xC0, 0xC0),
                strong_text: Color32::from_rgb(0xE5, 0xE5, 0xE7),
                secondary_text: Color32::from_rgb(0xA0, 0xA0, 0xA0),
                faint_text: Color32::from_rgb(0x7A, 0x7A, 0x7E),
                accent_bg: Color32::from_rgb(0x00, 0x35, 0x55),
                accent_text: Color32::from_rgb(0x52, 0xA5, 0xF6),
                field_bg: Color32::from_rgb(0x1C, 0x1C, 0x1E),
                field_border: Color32::from_rgb(0x48, 0x48, 0x4A),
                card_bg: Color32::from_rgb(0x2C, 0x2C, 0x2E),
                hover_bg: Color32::from_rgb(0x2D, 0x30, 0x33),
                grid_minor: Color32::from_rgba_unmultiplied(0x3A, 0x3A, 0x40, 0x80),
                grid_major: Color32::from_rgba_unmultiplied(0x52, 0x54, 0x60, 0xA8),
                selection: Color32::from_rgb(0x0A, 0x84, 0xFF),
                selection_fill: Color32::from_rgba_unmultiplied(0x0A, 0x84, 0xFF, 0x30),
                guide: Color32::from_rgb(0x32, 0xD7, 0x4B),
                port_idle: Color32::from_rgba_unmultiplied(0x52, 0xA5, 0xF6, 0xB8),
                port_active: Color32::from_rgb(0x32, 0xD7, 0x4B),
                paper_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                error_text: Color32::from_rgb(0xFF, 0x69, 0x61),
            },
        }
    }
}

pub fn to_color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

pub fn from_color32(c: Color32) -> Rgba {
    Rgba::rgba(c.r(), c.g(), c.b(), c.a())
}

pub fn apply_theme(ctx: &egui::Context, scheme: ColorScheme) {
    let p = UiPalette::for_scheme(scheme);
    let mut visuals = if scheme.is_dark() {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = p.panel_bg;
    visuals.window_fill = p.card_bg;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.extreme_bg_color = p.field_bg;
    visuals.faint_bg_color = p.workspace_bg;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent_bg;
    visuals.selection.stroke = Stroke::new(1.0, p.accent_text);
    visuals.hyperlink_color = p.accent_text;

    visuals.widgets.noninteractive.bg_fill = p.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = p.field_bg;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.field_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = p.hover_bg;
    visuals.widgets.hovered.weak_bg_fill = p.hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.strong_border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.strong_text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = p.accent_bg;
    visuals.widgets.active.weak_bg_fill = p.accent_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_text);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.accent_text);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    visuals.widgets.open.bg_fill = p.hover_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.strong_border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.strong_text);
    visuals.widgets.open.corner_radius = CornerRadius::same(4);

    let mut style = Style {
        visuals,
        ..(*ctx.global_style()).clone()
    };
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(6.0, 3.0);
    style.spacing.interact_size = egui::vec2(24.0, 22.0);
    ctx.set_global_style(style);
}

/// Loads system Noto Sans (with full Vietnamese glyph coverage) alongside egui defaults.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let regular_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_regular".to_string(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "ui_regular".to_string());
            }
            break;
        }
    }
    let bold_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    for path in bold_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("ui_bold".to_string(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .insert(FontFamily::Name("Bold".into()), vec!["ui_bold".to_string(), "ui_regular".to_string()]);
            break;
        }
    }
    ctx.set_fonts(fonts);
}
