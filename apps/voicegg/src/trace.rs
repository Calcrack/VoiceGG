//! The horizon: what the microphone hears above the line, what other people hear below it.
//! Every column is one real reading from the engine. Nothing is smoothed or invented.
use crate::theme::palette;
use eframe::egui::{Color32, Mesh, Rect, Role, Sense, Stroke, Ui, WidgetInfo, vec2};
use std::collections::VecDeque;

/// Readings kept: enough for a window 640 points wide.
pub const KEEP: usize = 128;
const STEP: f32 = 5.0;
const BAR: f32 = 3.0;
/// Preferred and smallest height of the whole strip.
pub const TALL: f32 = 136.0;
pub const SHORT: f32 = 72.0;
const FLOOR_DB: f32 = 60.0;

/// 0 at -60 dB or less, 1 at full scale.
pub fn height(level: f32) -> f32 {
    (1.0 + 20.0 * level.max(1e-6).log10() / FLOOR_DB).clamp(0.0, 1.0)
}

pub fn show(ui: &mut Ui, readings: &VecDeque<(f32, f32)>, out: Color32, tall: f32, name: &str) {
    let p = palette(ui);
    let size = vec2(ui.available_width(), tall);
    let (bed, r) = ui.allocate_exact_size(size, Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    let painter = ui.painter().with_clip_rect(bed);
    painter.rect_filled(bed, 0.0, p.bed);
    let line = bed.center().y.round();
    let half = tall / 2.0 - 8.0;
    // One plain mesh: far less to send to the graphics card than a shape per bar.
    let mut bars = Mesh::default();
    let snap = ui.pixels_per_point();
    let snap = |v: f32| (v * snap).round() / snap;
    for (i, &(before, after)) in readings.iter().rev().enumerate() {
        let x = snap(bed.right() - (i + 1) as f32 * STEP);
        if x < bed.left() - BAR {
            break;
        }
        let (up, down) = (height(before) * half, height(after) * half);
        if up >= 0.5 {
            let bar = Rect::from_min_size((x, line - 2.0 - up).into(), vec2(BAR, up));
            bars.add_colored_rect(bar, p.raw);
        }
        if down >= 0.5 {
            let bar = Rect::from_min_size((x, line + 2.0).into(), vec2(BAR, down));
            bars.add_colored_rect(bar, out);
        }
    }
    painter.add(bars);
    painter.hline(bed.x_range(), line, Stroke::new(1.0, p.edge));
}

#[cfg(test)]
mod tests {
    #[test]
    fn scale_matches_decibels() {
        assert_eq!(super::height(1.0), 1.0);
        assert!((super::height(0.031_623) - 0.5).abs() < 1e-4); // -30 dB
        assert_eq!(super::height(0.0), 0.0);
    }
}
