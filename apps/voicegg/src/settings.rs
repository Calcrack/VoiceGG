//! Settings: appearance, what the engine measures, and leaving for good.
use crate::link::View;
use crate::theme::{self, KEY, palette, space};
use crate::widgets::{self, key, note};
use crate::{App, Page, home};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, RichText, Ui, vec2};
use voicegg_core::protocol::{Request, Status};
use voicegg_core::shortcut::Shortcut;
use voicegg_windows::devices::{CABLE_NAME, is_unnamed};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    General,
    Audio,
    About,
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(space::GROUP);
    ui.label(RichText::new(title).font(theme::strong(theme::VALUE)));
    ui.add_space(space::TIGHT);
}

fn fact(ui: &mut Ui, name: &str, value: &str) {
    let row = vec2(ui.available_width(), 20.0);
    let across = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(row, across, |ui| {
        let dim = palette(ui).dim;
        ui.label(RichText::new(name).color(dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(value).truncate());
        });
    });
}

/// A name and its options on one line.
fn options(ui: &mut Ui, name: &str, names: &[&str], now: usize) -> Option<usize> {
    ui.horizontal(|ui| {
        let across = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(64.0, KEY), across, |ui| {
            ui.set_min_width(64.0);
            ui.label(name);
        });
        widgets::choice(ui, name, names, now)
    })
    .inner
}

impl App {
    pub fn settings(&mut self, ui: &mut Ui, v: &View) {
        if self.choosing_key {
            self.read_key(ui);
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.page = Page::Home;
        }
        let bench = egui::Frame::new()
            .fill(palette(ui).bench)
            .inner_margin(egui::Margin {
                left: 20,
                right: 20,
                top: 8,
                bottom: 8,
            });
        egui::CentralPanel::default().frame(bench).show(ui, |ui| {
            let area = egui::ScrollArea::vertical();
            area.scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| self.sections(ui, v));
        });
    }

    /// The next combination pressed becomes the one that mutes. Escape leaves it as it was.
    fn read_key(&mut self, ui: &Ui) {
        let pressed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *physical_key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, place, held)) = pressed else {
            return;
        };
        if key == egui::Key::Escape {
            self.choosing_key = false;
        } else if key == egui::Key::Backspace {
            self.choosing_key = false;
            self.link.send(Request::SetMuteKey(String::new()));
        } else {
            // With Shift or AltGr held the key may be read as a symbol; its place still tells.
            let made = [Some(key), place]
                .into_iter()
                .flatten()
                .find_map(|k| Shortcut::new(held.ctrl, held.alt, held.shift, k.name()));
            if let Some(made) = made {
                self.choosing_key = false;
                self.link.send(Request::SetMuteKey(made.to_string()));
            }
        }
    }

    fn mute_key(&mut self, ui: &mut Ui, s: &Status) {
        let name = self.t("Atajo para silenciar", "Mute shortcut");
        ui.horizontal(|ui| {
            ui.label(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = match s.settings.mute_key.as_str() {
                    _ if self.choosing_key => self.t("Pulsa las teclas", "Press the keys"),
                    "" => self.t("Ninguno", "None"),
                    key => key,
                };
                let r = key(ui, text, vec2(168.0, KEY));
                r.widget_info(|| {
                    let name = format!("{name}: {text}");
                    egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                });
                if r.clicked() {
                    self.choosing_key = !self.choosing_key;
                }
            });
        });
        if self.choosing_key {
            note(
                ui,
                self.t(
                    "Con Ctrl o Alt, o una tecla F. Retroceso lo quita.",
                    "With Ctrl or Alt, or an F key. Backspace removes it.",
                ),
            );
        } else if s.mute_key_taken {
            let color = palette(ui).lamp;
            let text = self.t(
                "Otra app ya usa esa combinación. Elige otra.",
                "Another app already uses it. Choose another.",
            );
            ui.label(RichText::new(text).size(theme::NOTE).color(color));
        }
    }

    /// Fits the standard window whole; a smaller one scrolls with the wheel.
    fn sections(&mut self, ui: &mut Ui, v: &View) {
        let title = self.t("Ajustes", "Settings");
        if widgets::page_title(ui, self.t("Volver", "Back"), title) {
            self.choosing_key = false;
            self.page = Page::Home;
        }
        let Some(s) = &v.status else { return };
        ui.add_space(space::NEAR);
        let names = [
            self.t("General", "General"),
            self.t("Audio", "Audio"),
            self.t("Acerca de", "About"),
        ];
        let title = self.t("Apartado", "Section");
        if let Some(i) = widgets::choice(ui, title, &names, self.tab as usize) {
            self.tab = [Tab::General, Tab::Audio, Tab::About][i];
            self.choosing_key = false;
        }
        ui.add_space(space::NEAR);
        match self.tab {
            Tab::General => self.general(ui, s),
            Tab::Audio => self.audio(ui, s, v),
            Tab::About => self.about(ui, s),
        }
    }

    fn general(&mut self, ui: &mut Ui, s: &Status) {
        let on = s.settings.start_with_windows;
        if widgets::switch(ui, self.t("Iniciar con Windows", "Start with Windows"), on) {
            self.link.send(Request::SetStartWithWindows(!on));
        }
        if self.repository.is_some() {
            let on = s.settings.check_updates;
            let text = self.t(
                "Avisar de versiones nuevas (GitHub)",
                "Tell me about new versions (GitHub)",
            );
            if widgets::switch(ui, text, on) {
                self.link.send(Request::SetCheckUpdates(!on));
            }
        }
        self.mute_key(ui, s);
        let codes = ["system", "light", "dark"];
        let names = [
            "Windows",
            self.t("Claro", "Light"),
            self.t("Oscuro", "Dark"),
        ];
        let now = codes.iter().position(|c| *c == s.settings.theme);
        if let Some(i) = options(ui, self.t("Tema", "Theme"), &names, now.unwrap_or(0)) {
            self.link.send(Request::SetTheme(codes[i].into()));
        }
        let codes = ["system", "es", "en"];
        let names = ["Windows", "Español", "English"];
        let now = codes.iter().position(|c| *c == s.settings.language);
        if let Some(i) = options(ui, self.t("Idioma", "Language"), &names, now.unwrap_or(0)) {
            self.link.send(Request::SetLanguage(codes[i].into()));
        }
    }

    /// Where the user hears themself. Never the loudspeakers by surprise: it is the Windows
    /// output until something is chosen, and nothing plays until "Hear myself" is pressed.
    fn headphones(&mut self, ui: &mut Ui, s: &Status, v: &View) {
        let auto = self.t("Salida de Windows", "Windows output");
        let chosen = match &s.settings.monitor_output {
            None => auto,
            Some(id) => v.outputs.iter().find(|d| &d.id == id).map_or_else(
                || self.t("No conectados", "Not connected"),
                |d| d.name.as_str(),
            ),
        };
        let r = egui::ComboBox::from_id_salt("headphones")
            .selected_text(chosen)
            .width(ui.available_width())
            .truncate()
            .show_ui(ui, |ui| {
                let p = palette(ui);
                ui.visuals_mut().selection.bg_fill = p.bed;
                ui.visuals_mut().selection.stroke.color = p.ink;
                let now = s.settings.monitor_output.as_ref();
                if ui.selectable_label(now.is_none(), auto).clicked() {
                    self.link.send(Request::SetMonitorOutput(None));
                }
                for d in &v.outputs {
                    if ui.selectable_label(now == Some(&d.id), &d.name).clicked() {
                        self.link
                            .send(Request::SetMonitorOutput(Some(d.id.clone())));
                    }
                }
            })
            .response;
        r.widget_info(|| {
            let name = format!("{}: {chosen}", self.t("Audífonos", "Headphones"));
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name)
        });
        widgets::focus_ring(ui, &r);
        ui.add_space(space::TIGHT);
        let mut k = self.monitor_volume.unwrap_or(s.settings.monitor_volume);
        let name = self.t("Volumen", "Volume");
        ui.horizontal(|ui| {
            ui.label(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.allocate_ui_with_layout(vec2(48.0, 22.0), *ui.layout(), |ui| {
                    ui.set_min_width(48.0);
                    ui.label(RichText::new(format!("{k} %")).font(theme::strong(theme::BODY)));
                });
                ui.spacing_mut().interact_size.y = 22.0;
                ui.spacing_mut().slider_width = ui.available_width() - space::NEAR;
                ui.visuals_mut().widgets.inactive.bg_fill = palette(ui).edge; // the rail
                let r = ui.add(egui::Slider::new(&mut k, 10..=100).show_value(false));
                r.widget_info(|| egui::WidgetInfo::slider(true, f64::from(k), name));
                widgets::focus_ring(ui, &r);
                if r.changed() {
                    self.monitor_volume = Some(k);
                    self.link.send(Request::SetMonitorVolume(k));
                } else if !r.dragged() && s.settings.monitor_volume == k {
                    self.monitor_volume = None;
                }
            });
        });
        note(
            ui,
            self.t(
                "Solo cambia lo que oyes tú, no lo que sale.",
                "Only changes what you hear, not what goes out.",
            ),
        );
        self.hear_key(ui, s, vec2(ui.available_width(), KEY));
        self.hear_notes(ui, s);
    }

    fn audio(&mut self, ui: &mut Ui, s: &Status, v: &View) {
        ui.label(
            RichText::new(self.t("Escucharme", "Hear myself")).font(theme::strong(theme::VALUE)),
        );
        ui.add_space(space::TIGHT);
        self.headphones(ui, s, v);

        section(ui, self.t("Micrófono virtual", "Virtual microphone"));
        let missing = self.t("Sin instalar", "Not installed");
        ui.horizontal(|ui| {
            let unnamed = s.cable.as_deref().is_some_and(is_unnamed);
            let room = ui.available_width() - if unnamed { 122.0 } else { 0.0 };
            ui.scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(s.cable.as_deref().unwrap_or(missing)).truncate());
            });
            if unnamed {
                let place = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(place, |ui| {
                    let r = key(ui, self.t("Renombrar", "Rename"), vec2(114.0, KEY));
                    if r.on_hover_text(CABLE_NAME).clicked() {
                        self.link.send(Request::NameCable);
                    }
                });
            }
        });
        if s.cable.is_some() {
            self.cable_credit(ui);
        }
        if s.cable.is_some() && !s.cable_is_microphone {
            let text = self.t(
                "Usarlo en todas las apps (Windows)",
                "Use it in every app (Windows)",
            );
            if key(ui, text, vec2(ui.available_width(), KEY)).clicked() {
                home::open_settings("ms-settings:sound");
            }
        }

        section(ui, self.t("Archivo de Sonar", "Sonar file"));
        self.model_source(ui, v);
    }

    fn about(&mut self, ui: &mut Ui, s: &Status) {
        fact(ui, self.t("Versión", "Version"), env!("CARGO_PKG_VERSION"));
        let none = "-";
        let live = s.process_ms > 0.0;
        let show = |text: String| if live { text } else { none.into() };
        fact(
            ui,
            self.t("Modelo en uso", "Model in use"),
            s.model.as_deref().unwrap_or(none),
        );
        fact(
            ui,
            self.t("Retardo medido", "Measured delay"),
            &show(format!("{} ms", s.delay_ms)),
        );
        fact(
            ui,
            self.t("Reserva contra cortes", "Buffer against dropouts"),
            &show(format!("{} ms", s.cushion_ms)),
        );
        fact(
            ui,
            self.t("Microcortes en esta sesión", "Dropouts this session"),
            &show(s.output_glitches.to_string()),
        );
        if let Some(e) = &s.last_error {
            note(ui, e);
        }
        ui.add_space(space::NEAR);
        let half = vec2((ui.available_width() - space::NEAR) / 2.0, KEY);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(s.settings.enabled, |ui| {
                if key(ui, self.t("Reiniciar motor", "Restart engine"), half).clicked() {
                    self.link.send(Request::RestartEngine);
                }
            });
            let why = self.t("Los demás dejan de oírte.", "Others stop hearing you.");
            let quit = key(ui, self.t("Salir por completo", "Quit completely"), half);
            if quit.on_hover_text(why).clicked() {
                self.link.quit();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        section(ui, self.t("Licencias", "Licences"));
        self.cable_credit(ui);
        let link = |ui: &mut Ui, text: &str, to: &str| {
            ui.hyperlink_to(RichText::new(text).size(theme::NOTE), to);
        };
        link(
            ui,
            self.t(
                "FastEnhancer, de Sunghwan Ahn",
                "FastEnhancer, by Sunghwan Ahn",
            ),
            "https://github.com/aask1357/fastenhancer",
        );
        link(
            ui,
            self.t(
                "Medium v9 y Tono 9, de nglmercer",
                "Medium v9 and Tono 9, by nglmercer",
            ),
            "https://github.com/hernan-lc/fastenhancer-students",
        );
        link(
            ui,
            self.t(
                "faster-enhancer.c, de Gyeongmin Kim",
                "faster-enhancer.c, by Gyeongmin Kim",
            ),
            "https://github.com/kdrkdrkdr/faster-enhancer.c",
        );
        note(
            ui,
            self.t(
                "Si ganas dinero con tus directos: los autores de FastEnhancer avisan de que sus modelos se entrenaron en parte con datos no comerciales. Usarlos así es bajo tu responsabilidad.",
                "If you earn money streaming: FastEnhancer's authors warn that their models were partly trained on non-commercial data. Using them that way is at your own risk.",
            ),
        );
        note(
            ui,
            self.t(
                "Sonar es de SteelSeries. VoiceGG no lo incluye ni tiene relación con ellos.",
                "Sonar belongs to SteelSeries. VoiceGG does not include it and is not related to them.",
            ),
        );
    }
}
