//! Colours and fonts. The palette comes from the icon: a violet and magenta phoenix on deep blue.
use crate::tree::Band;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle, Theme,
    Visuals,
};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub canvas: Color32,
    pub dots: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub field: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    /// Coloured text and lines on a panel, where the accent itself would be too dark.
    pub violet: Color32,
    /// The second series in a chart. Checked for colour-blind separation from `violet`.
    pub teal: Color32,
    pub green: Color32,
    pub lime: Color32,
    pub amber: Color32,
    pub red: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const DARK: Palette = Palette {
    canvas: hex(0x07080F),
    dots: hex(0x1F2336),
    panel: hex(0x0D0F1B),
    card: hex(0x151827),
    field: hex(0x090B14),
    border: hex(0x282D43),
    text: hex(0xE8ECFB),
    muted: hex(0x949CBD),
    accent: hex(0x7C3AED),
    violet: hex(0xA97BF8),
    teal: hex(0x0D9488),
    green: hex(0x4ADE80),
    lime: hex(0xA3E635),
    amber: hex(0xFBBF24),
    red: hex(0xF87171),
};

const LIGHT: Palette = Palette {
    canvas: hex(0xF6F6FB),
    dots: hex(0xD5D6E4),
    panel: hex(0xFFFFFF),
    card: hex(0xFFFFFF),
    field: hex(0xF7F7FC),
    border: hex(0xDCDDEA),
    text: hex(0x14162A),
    muted: hex(0x5C6180),
    accent: hex(0x6D28D9),
    violet: hex(0x7C3AED),
    teal: hex(0x0D9488),
    green: hex(0x15803D),
    lime: hex(0x4D7C0F),
    amber: hex(0xA35200),
    red: hex(0xC42A2A),
};

impl Palette {
    pub fn of(visuals: &Visuals) -> &'static Palette {
        if visuals.dark_mode { &DARK } else { &LIGHT }
    }
    pub fn band(&self, band: Band) -> Color32 {
        match band {
            Band::TooEarly => self.muted,
            Band::Strong => self.green,
            Band::Moderate => self.lime,
            Band::Weak => self.amber,
            Band::Poor => self.red,
        }
    }
    /// For a validation score, 0-100.
    pub fn score(&self, score: f64) -> Color32 {
        match score {
            s if s >= 70.0 => self.green,
            s if s >= 40.0 => self.amber,
            _ => self.red,
        }
    }
    pub fn status(&self, status: &str) -> Color32 {
        match status {
            "complete" => self.green,
            "in-progress" => self.amber,
            _ => self.muted,
        }
    }
}

/// A niche's own colour, stored as #RRGGBB.
pub fn color(text: &str) -> Color32 {
    Color32::from_hex(text).unwrap_or(Color32::GRAY)
}

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

/// The system's own interface font, so the app looks at home. egui's font is the fallback.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    let first = |paths: &[&str]| paths.iter().find_map(|p| std::fs::read(p).ok());
    let regular = first(&[
        "C:/Windows/Fonts/segoeui.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]);
    let bold = first(&[
        "C:/Windows/Fonts/seguisb.ttf",
        "/usr/share/fonts/truetype/inter/Inter-SemiBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ]);
    if let Some(bytes) = regular {
        let data = Arc::new(FontData::from_owned(bytes));
        fonts.font_data.insert("system".into(), data);
        let list = fonts.families.entry(FontFamily::Proportional).or_default();
        list.insert(0, "system".into());
    }
    let mut family = fonts.families[&FontFamily::Proportional].clone();
    if let Some(bytes) = bold {
        let data = Arc::new(FontData::from_owned(bytes));
        fonts.font_data.insert("system-bold".into(), data);
        family.insert(0, "system-bold".into());
    }
    fonts.families.insert(FontFamily::Name("strong".into()), family);
    fonts
}

fn visuals(p: &Palette, dark: bool) -> Visuals {
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    let round = CornerRadius::same(7);
    v.weak_text_color = Some(p.muted);
    v.panel_fill = p.panel;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(9);
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.code_bg_color = p.field;
    v.faint_bg_color = p.field;
    v.hyperlink_color = p.violet;
    v.error_fg_color = p.red;
    v.warn_fg_color = p.amber;
    v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.55 } else { 0.22 });
    v.selection.stroke = Stroke::new(1.5, if dark { p.violet.lerp_to_gamma(Color32::WHITE, 0.6) } else { p.accent });
    let w = &mut v.widgets;
    for (state, fill, line) in [
        (&mut w.noninteractive, p.panel, p.border),
        (&mut w.inactive, p.card, p.border),
        (&mut w.hovered, p.card.lerp_to_gamma(p.accent, 0.14), p.muted),
        (&mut w.active, p.card.lerp_to_gamma(p.accent, 0.26), p.violet),
        (&mut w.open, p.card.lerp_to_gamma(p.accent, 0.14), p.muted),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, line);
        state.fg_stroke = Stroke::new(1.2, p.text);
        state.corner_radius = round;
        state.expansion = 0.0;
    }
    // egui shows bold text in this colour, not in a heavier font.
    w.active.fg_stroke.color = if dark { Color32::WHITE } else { Color32::BLACK };
    v
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_visuals_of(Theme::Dark, visuals(&DARK, true));
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT, false));
    ctx.all_styles_mut(|style| {
        let sizes =
            [(TextStyle::Small, 11.5), (TextStyle::Body, 13.5), (TextStyle::Button, 13.5), (TextStyle::Heading, 19.0)];
        for (name, size) in sizes {
            style.text_styles.insert(name, FontId::proportional(size));
        }
        style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.icon_width = 17.0;
        style.spacing.icon_width_inner = 11.0;
        style.spacing.scroll.floating_allocated_width = 10.0;
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.window_margin = Margin::same(18);
    });
}
