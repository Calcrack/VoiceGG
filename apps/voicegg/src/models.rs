//! What each model is for. Every claim comes from docs/MODEL_COMPARISON.md.
use crate::theme::{self, KEY, palette};
use crate::{App, widgets};
use eframe::egui::{self, FontId, RichText, TextFormat, Ui, text::LayoutJob};
use voicegg_core::config::CLEANERS;
use voicegg_core::model::fast_processor;
use voicegg_core::protocol::{Request, Status};

/// In the order of `CLEANERS`.
const NAMES: [&str; 5] = [
    "SteelSeries Sonar",
    "Medium v9 (experimental)",
    "FastEnhancer M",
    "Tono 9 (experimental)",
    "FastEnhancer S",
];

pub fn index(s: &Status) -> usize {
    let now = CLEANERS.iter().position(|c| *c == s.settings.cleaner);
    now.unwrap_or(0)
}

impl App {
    fn purpose(&self, model: usize) -> &'static str {
        match model {
            0 => self.t(
                "Casi silencio en las pausas. Pierde más voz al susurrar o cantar. Necesita tu archivo de SteelSeries.",
                "Near silence in pauses. Loses more voice when whispering or singing. Needs your SteelSeries file.",
            ),
            1 => self.t(
                "Pausas calladas y buena voz a distancia. Limpia peor los ladridos.",
                "Quiet pauses and good voice at a distance. Cleans barking worse.",
            ),
            2 => self.t(
                "El que menos susurros pierde. Deja más ruido en las pausas.",
                "Loses the fewest whispers. Leaves more noise in pauses.",
            ),
            3 => self.t(
                "Silencio total en las pausas. Pierde más susurros.",
                "Total silence in pauses. Loses more whispers.",
            ),
            _ => self.t(
                "El más ligero. Para procesadores sin AVX2.",
                "The lightest. For processors without AVX2.",
            ),
        }
    }

    /// Model at work and what it costs. On the main screen because it is judged by ear.
    pub fn model(&self, ui: &mut Ui, s: &Status) {
        let cpu = format!("CPU {:.1} %", s.model_cpu);
        let cpu = if self.es { cpu.replace('.', ",") } else { cpu };
        let now = index(s);
        // As wide as the longest reading, so the menu does not move with it.
        let room = if s.model_cpu > 0.0 { 68.0 } else { 0.0 };
        let r = ui
            .horizontal(|ui| {
                let r = egui::ComboBox::from_id_salt("model")
                    .selected_text(NAMES[now])
                    .width(ui.available_width() - room)
                    .height(12.0 * KEY)
                    .show_ui(ui, |ui| {
                        let p = palette(ui);
                        ui.visuals_mut().selection.bg_fill = p.bed;
                        ui.set_min_width(300.0);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        for (i, name) in NAMES.iter().enumerate() {
                            if i == 4 && i != now && fast_processor() {
                                continue;
                            }
                            let mut text = LayoutJob::default();
                            let format = |font, color| TextFormat::simple(font, color);
                            text.append(name, 0.0, format(theme::strong(theme::BODY), p.ink));
                            let small = FontId::proportional(theme::NOTE);
                            text.append(
                                &format!("\n{}", self.purpose(i)),
                                0.0,
                                format(small, p.dim),
                            );
                            if ui.selectable_label(i == now, text).clicked() && i != now {
                                self.link.send(Request::SetCleaner(CLEANERS[i].into()));
                            }
                        }
                    })
                    .response;
                if room > 0.0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let text = RichText::new(cpu).size(theme::NOTE).color(palette(ui).dim);
                        ui.label(text).on_hover_text(self.t(
                    "Parte de todo el procesador que usa la IA, sin contar el resto de VoiceGG.",
                    "Share of the whole processor used by the AI, without the rest of VoiceGG.",
                ));
                    });
                }
                r
            })
            .inner;
        r.widget_info(|| {
            let name = format!("{}: {}", self.t("Modelo", "Model"), NAMES[now]);
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name)
        });
        widgets::focus_ring(ui, &r);
        r.on_hover_text(self.purpose(now));
    }
}
