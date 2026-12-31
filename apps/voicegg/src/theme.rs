//! Design tokens. Every colour, size and radius in the window comes from here; see DESIGN.md.
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Theme, Vec2, Visuals, epaint::text::VariationCoords, style::HandleShape,
};
use std::sync::Arc;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Names come from the workbench, not from a scale of greys.
pub struct Palette {
    /// The window itself.
    pub bench: Color32,
    /// Recessed: the trace, and rails.
    pub bed: Color32,
    /// Raised: things to press.
    pub key: Color32,
    pub key_hover: Color32,
    pub edge: Color32,
    pub ink: Color32,
    pub dim: Color32,
    /// Sound as it comes in.
    pub raw: Color32,
    /// Sound after cleaning. Also the only accent: main action, selection, focus.
    pub clear: Color32,
    pub on_clear: Color32,
    /// Needs a look.
    pub lamp: Color32,
    /// Stops the user from working.
    pub fault: Color32,
}

pub static DARK: Palette = Palette {
    bench: rgb(0x171A1B),
    bed: rgb(0x0E1011),
    key: rgb(0x262B2D),
    key_hover: rgb(0x30373A),
    edge: rgb(0x3A4245),
    ink: rgb(0xECF0EE),
    dim: rgb(0xA2ACAA),
    raw: rgb(0x8B9694),
    clear: rgb(0x7FD6C2),
    on_clear: rgb(0x0A1F1B),
    lamp: rgb(0xF2B65C),
    fault: rgb(0xF58B7A),
};

pub static LIGHT: Palette = Palette {
    bench: rgb(0xF0F2F0),
    bed: rgb(0xE1E5E2),
    key: rgb(0xFFFFFF),
    key_hover: rgb(0xF7FAF8),
    edge: rgb(0xBDC5C1),
    ink: rgb(0x151E1C),
    dim: rgb(0x4A5552),
    raw: rgb(0x6C7774),
    clear: rgb(0x0A6B5C),
    on_clear: rgb(0xFFFFFF),
    lamp: rgb(0x7D4A00),
    fault: rgb(0xA92C1B),
};

pub fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

/// Spacing, on a 4-point grid.
pub mod space {
    pub const TIGHT: f32 = 4.0;
    pub const NEAR: f32 = 8.0;
    pub const GROUP: f32 = 20.0;
    /// Left and right margin of everything except the trace, which touches both edges.
    pub const MARGIN: f32 = 20.0;
}

pub const RADIUS: u8 = 5;
/// Height of anything to press.
pub const KEY: f32 = 34.0;
/// Height of the one main action.
pub const MAIN_KEY: f32 = 44.0;
/// Seconds. Used only when something changes, never in a loop.
pub const MOTION: f32 = 0.12;

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}
pub const TITLE: f32 = 27.0;
pub const VALUE: f32 = 17.0;
pub const BODY: f32 = 15.0;
pub const NOTE: f32 = 13.0;

/// Bahnschrift is the DIN typeface that comes with Windows: the lettering of instruments and
/// equipment. It is read from the system, never copied. Without it, egui's own font is used.
fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let dir = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let file = std::path::Path::new(&dir).join(r"Fonts\bahnschrift.ttf");
    let mut strong = f.families[&FontFamily::Proportional].clone();
    if let Ok(bytes) = std::fs::read(file) {
        let data = FontData::from_owned(bytes);
        for (name, weight) in [("din", 400.0), ("din-strong", 600.0)] {
            let mut d = data.clone();
            d.tweak.coords = VariationCoords::new([(b"wght", weight)]);
            d.tweak.y_offset_factor = 0.08; // its capitals sit high in the line
            f.font_data.insert(name.into(), Arc::new(d));
        }
        let body = f.families.entry(FontFamily::Proportional).or_default();
        body.insert(0, "din".into());
        strong.insert(0, "din-strong".into());
    }
    f.families.insert(FontFamily::Name("strong".into()), strong);
    f
}

fn visuals(p: &Palette, base: Visuals) -> Visuals {
    let mut v = base;
    let radius = CornerRadius::same(RADIUS);
    v.panel_fill = p.bench;
    v.window_fill = p.key;
    v.window_stroke = Stroke::new(1.0, p.edge);
    v.extreme_bg_color = p.bed;
    v.faint_bg_color = p.key;
    v.hyperlink_color = p.clear;
    v.warn_fg_color = p.lamp;
    v.error_fg_color = p.fault;
    v.selection.bg_fill = p.clear;
    v.selection.stroke = Stroke::new(1.0, p.on_clear);
    v.menu_corner_radius = radius;
    v.window_corner_radius = radius;
    v.slider_trailing_fill = true;
    v.handle_shape = HandleShape::Rect { aspect_ratio: 0.5 };
    v.weak_text_color = Some(p.dim);
    let w = &mut v.widgets;
    for (state, fill, edge) in [
        (&mut w.noninteractive, p.bench, p.edge),
        (&mut w.inactive, p.key, p.edge),
        (&mut w.hovered, p.key_hover, p.dim),
        (&mut w.active, p.key_hover, p.clear),
        (&mut w.open, p.key_hover, p.dim),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, edge);
        state.fg_stroke = Stroke::new(1.0, p.ink);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    v
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_visuals_of(Theme::Dark, visuals(&DARK, Visuals::dark()));
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT, Visuals::light()));
    ctx.all_styles_mut(|s| {
        let body = FontFamily::Proportional;
        s.text_styles = [
            (TextStyle::Heading, strong(TITLE)),
            (TextStyle::Body, FontId::new(BODY, body.clone())),
            (TextStyle::Button, FontId::new(BODY, body.clone())),
            (TextStyle::Small, FontId::new(NOTE, body)),
            (
                TextStyle::Monospace,
                FontId::new(NOTE, FontFamily::Monospace),
            ),
        ]
        .into();
        s.animation_time = MOTION;
        s.spacing.item_spacing = Vec2::new(space::NEAR, space::TIGHT);
        s.spacing.interact_size.y = KEY;
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.slider_rail_height = 4.0;
        s.interaction.selectable_labels = false;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let l = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b()) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    /// WCAG 2.2 AA: 4.5 for text, 3 for shapes that carry meaning.
    #[test]
    fn both_themes_are_readable() {
        for (name, p) in [("dark", &DARK), ("light", &LIGHT)] {
            for (what, text, under) in [
                ("ink", p.ink, p.bench),
                ("ink on key", p.ink, p.key),
                ("ink on hover", p.ink, p.key_hover),
                ("dim", p.dim, p.bench),
                ("dim on bed", p.dim, p.bed),
                ("clear", p.clear, p.bench),
                ("main key", p.on_clear, p.clear),
                ("lamp", p.lamp, p.bench),
                ("fault", p.fault, p.bench),
            ] {
                let c = contrast(text, under);
                assert!(c >= 4.5, "{name} {what}: {c:.2}");
            }
            for (what, mark) in [("raw", p.raw), ("clear", p.clear)] {
                let c = contrast(mark, p.bed);
                assert!(c >= 3.0, "{name} {what} on bed: {c:.2}");
            }
        }
    }
}
