//! Finishing touches for the voice. Every control says what it is for.
use crate::link::View;
use crate::theme::{self, KEY, palette, space};
use crate::widgets::{self, key, note};
use crate::{App, Page};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, RichText, Ui, vec2};
use voicegg_core::protocol::Request;
use voicegg_core::sound::{GAMING, Sound, TONE, VOLUME};

/// A name, its value in dB, the slider, and what it is for.
fn dial(ui: &mut Ui, name: &str, about: &str, value: &mut i8, most: i8) {
    ui.add_space(space::NEAR);
    ui.horizontal(|ui| {
        let across = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(96.0, 24.0), across, |ui| {
            ui.set_min_width(96.0);
            ui.label(name);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = match *value {
                0 => "0 dB".into(),
                v => format!("{v:+} dB"),
            };
            let size = vec2(52.0, 24.0);
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.allocate_ui_with_layout(size, right, |ui| {
                ui.set_min_width(size.x);
                ui.label(RichText::new(text).font(theme::strong(theme::BODY)));
            });
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().slider_width = ui.available_width();
            ui.visuals_mut().widgets.inactive.bg_fill = palette(ui).edge; // the rail
            ui.visuals_mut().slider_trailing_fill = false; // it starts in the middle
            let now = f64::from(*value);
            let r = ui.add(egui::Slider::new(value, -most..=most).show_value(false));
            r.widget_info(|| egui::WidgetInfo::slider(true, now, name));
            widgets::focus_ring(ui, &r);
        });
    });
    note(ui, about);
}

impl App {
    pub fn sound(&mut self, ui: &mut Ui, v: &View) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.page = Page::Home;
        }
        let bench = egui::Frame::new()
            .fill(palette(ui).bench)
            .inner_margin(egui::Margin::symmetric(space::MARGIN as i8, 8));
        egui::CentralPanel::default().frame(bench).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| self.touches(ui, v));
        });
    }

    fn touches(&mut self, ui: &mut Ui, v: &View) {
        let title = self.t("Efectos de voz", "Voice effects");
        if widgets::page_title(ui, self.t("Volver", "Back"), title) {
            self.page = Page::Home;
        }
        let Some(s) = &v.status else { return };
        let saved = s.settings.sound;
        if self.draft == Some(saved) {
            self.draft = None;
        }
        let before = self.draft.unwrap_or(saved);
        let mut new = before;
        if s.settings.bypass() {
            let color = palette(ui).lamp;
            let text = self.t(
                "Estás sin IA: los efectos tampoco se aplican.",
                "You are without AI: effects are not applied either.",
            );
            ui.label(RichText::new(text).size(theme::NOTE).color(color));
        }

        ui.add_space(space::NEAR);
        let now = new.profile_in_use();
        let mine = s.settings.my_sound;
        let mut names = vec![self.t("Natural", "Natural"), "Gaming", "Stream"];
        if now.is_none() || mine.is_some() {
            names.push(self.t("Mío", "Mine"));
        }
        let title = self.t("Perfil", "Profile");
        if let Some(i) = widgets::choice(ui, title, &names, now.unwrap_or(3)) {
            new = match mine {
                Some(mine) if i == 3 => mine.over(new),
                _ => new.profile(i),
            };
        }
        note(
            ui,
            match now {
                Some(0) => self.t("Solo la IA, sin efectos.", "Only the AI, no effects."),
                Some(GAMING) => self.t(
                    "Que te entiendan por encima del juego.",
                    "To be understood over the game.",
                ),
                Some(_) => self.t(
                    "Voz pareja y con algo más de cuerpo.",
                    "An even voice with a little more body.",
                ),
                None => self.t(
                    "Tus ajustes. Se conservan al probar otro perfil.",
                    "Your own settings. Kept when you try another profile.",
                ),
            },
        );

        ui.add_space(space::NEAR);
        let title = self.t("Compresor", "Compressor");
        ui.label(title);
        let names = [
            self.t("No", "Off"),
            self.t("Suave", "Soft"),
            self.t("Medio", "Medium"),
            self.t("Fuerte", "Strong"),
        ];
        if let Some(i) = widgets::choice(ui, title, &names, new.compressor.into()) {
            new.compressor = i as u8;
        }
        note(
            ui,
            self.t(
                "Acerca lo bajito y lo fuerte. Resalta un poco las eses.",
                "Brings quiet and loud closer. Makes S sounds stand out a bit.",
            ),
        );

        ui.add_space(space::NEAR);
        let text = self.t("Quitar golpes y retumbes", "Remove thumps and rumble");
        if widgets::switch(ui, text, new.low_cut) {
            new.low_cut = !new.low_cut;
        }
        note(
            ui,
            self.t(
                "Filtro de graves: quita lo que hay por debajo de 85 Hz.",
                "Low cut filter: removes what is below 85 Hz.",
            ),
        );

        ui.add_space(space::NEAR);
        let text = self.t("Suavizar las eses", "Soften S sounds");
        if widgets::switch(ui, text, new.soft_s) {
            new.soft_s = !new.soft_s;
        }
        note(
            ui,
            self.t(
                "De-esser: solo actúa si una ese destaca.",
                "De-esser: acts only when an S stands out.",
            ),
        );

        // The included models always work this way.
        if s.settings.cleaner == "sonar" {
            ui.add_space(space::NEAR);
            let text = self.t(
                "Ayudar a la IA si hablo bajo",
                "Help the AI if I speak softly",
            );
            if widgets::switch(ui, text, new.quiet_voice) {
                new.quiet_voice = !new.quiet_voice;
            }
            note(
                ui,
                self.t(
                    "Le sube la voz a la IA y luego lo deshace.",
                    "Raises your voice for the AI, then undoes it.",
                ),
            );
        }

        dial(
            ui,
            self.t("Cuerpo", "Body"),
            self.t(
                "Graves de la voz (170 Hz). Menos, si suena sorda.",
                "Lows of the voice (170 Hz). Less, if it sounds muddy.",
            ),
            &mut new.body,
            TONE,
        );
        dial(
            ui,
            self.t("Presencia", "Presence"),
            self.t(
                "Consonantes (3 kHz). Más, para que se te entienda.",
                "Consonants (3 kHz). More, to be understood.",
            ),
            &mut new.clarity,
            TONE,
        );
        dial(
            ui,
            self.t("Volumen", "Volume"),
            self.t(
                "Salida hacia los demás. Un limitador la frena en −1 dB.",
                "Output to others. A limiter stops it at −1 dB.",
            ),
            &mut new.volume,
            VOLUME,
        );

        ui.add_space(space::NEAR + space::TIGHT);
        let half = vec2((ui.available_width() - space::NEAR) / 2.0, KEY);
        ui.horizontal(|ui| {
            self.hear_key(ui, s, half);
            ui.add_enabled_ui(new != Sound::default(), |ui| {
                if key(ui, self.t("Restablecer", "Reset"), half).clicked() {
                    new = Sound::default();
                }
            });
        });
        self.hear_notes(ui, s);
        if new != before {
            self.draft = Some(new);
            self.link.send(Request::SetSound(new));
        }
    }
}
