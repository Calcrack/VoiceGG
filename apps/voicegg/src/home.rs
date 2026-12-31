//! Main screen. Read from top to bottom it is the path of the voice: microphone, line, Discord.
use crate::link::{Import, View};
use crate::theme::{self, KEY, MAIN_KEY, Palette, palette, space};
use crate::widgets::{self, Icon, Kind, action, key, note, notice};
use crate::{App, Page, setup, trace, updates};
use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, Color32, RichText, Stroke, Ui, vec2};
use voicegg_core::icon::Glyph;
use voicegg_core::protocol::{Request, Status};
use voicegg_core::state::EngineState as S;
use voicegg_windows::cable_setup::{LICENSE_URL, ORIGIN_URL, Outcome, Step};
use voicegg_windows::devices::Endpoint;
use voicegg_windows::{Com, output_choice};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Lamp,
    Fault,
}

impl Tone {
    fn color(self, p: &Palette) -> Color32 {
        match self {
            Self::Plain => p.ink,
            Self::Lamp => p.lamp,
            Self::Fault => p.fault,
        }
    }
}

pub fn glyph(state: Option<S>) -> Glyph {
    match state {
        Some(S::Processing) => Glyph::Clean,
        Some(S::Bypass) => Glyph::Original,
        _ => Glyph::Silent,
    }
}

/// Content aligned to the side margins.
pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let margin = egui::Margin::symmetric(space::MARGIN as i8, 0);
    egui::Frame::new().inner_margin(margin).show(ui, add).inner
}

pub fn open_settings(page: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(page).spawn();
}

fn use_speaker(id: String) {
    std::thread::spawn(move || {
        let fixed = Com::new().and_then(|_com| output_choice::set_default_output(&id));
        if fixed.is_err() {
            open_settings("ms-settings:sound");
        }
    });
}

impl App {
    /// What is happening, and what it means for the user.
    fn describe(&self, s: &Status) -> (&'static str, &'static str, Tone) {
        match s.state {
            S::Processing => (
                self.t("Limpiando tu voz", "Cleaning your voice"),
                "",
                Tone::Plain,
            ),
            S::Bypass => (
                self.t("Voz sin limpiar", "Voice not cleaned"),
                self.t(
                    "Sin IA ni efectos: los demás oyen también el ruido.",
                    "No AI or effects: others hear the noise too.",
                ),
                Tone::Lamp,
            ),
            S::Muted => (
                self.t("Silenciado", "Muted"),
                self.t("Nadie te oye.", "Nobody can hear you."),
                Tone::Lamp,
            ),
            S::Stopped => (self.t("Apagado", "Off"), "", Tone::Plain),
            S::Initializing | S::Ready => (self.t("Preparando", "Getting ready"), "", Tone::Plain),
            S::Reconnecting => (
                self.t("Micrófono desconectado", "Microphone disconnected"),
                self.t(
                    "Vuelve a conectarlo y seguirá solo, o elige otro.",
                    "Plug it back in and it will resume, or choose another.",
                ),
                Tone::Lamp,
            ),
            S::ModelUnavailable => (
                self.t("Falta el modelo de IA", "AI model missing"),
                self.t(
                    "No sale sonido hasta que lo añadas.",
                    "No sound goes out until you add it.",
                ),
                Tone::Fault,
            ),
            S::InferenceError => (
                self.t("La IA se ha detenido", "The AI stopped"),
                self.t(
                    "Tu micro está en silencio para no enviar ruido.",
                    "Your mic is silent so no noise is sent.",
                ),
                Tone::Fault,
            ),
            S::DeviceError => (
                self.t("No se puede usar el micro", "Cannot use the microphone"),
                self.t(
                    "Elige otro, o permite el acceso al micrófono en Windows.",
                    "Choose another, or allow microphone access in Windows.",
                ),
                Tone::Fault,
            ),
        }
    }

    fn header(&mut self, ui: &mut Ui, v: &View) {
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(20.0, KEY), egui::Sense::hover());
            paint_mark(ui, mark.center(), glyph(v.status.as_ref().map(|s| s.state)));
            let dim = palette(ui).dim;
            ui.label(
                RichText::new("VoiceGG")
                    .font(theme::strong(theme::BODY))
                    .color(dim),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let name = self.t("Ajustes", "Settings");
                if widgets::icon_key(ui, Icon::Settings, name).clicked() {
                    self.page = Page::Settings;
                }
                self.new_version(ui, v);
            });
        });
    }

    /// A link to the page of the newer version. Installing it is up to the user.
    fn new_version(&self, ui: &mut Ui, v: &View) {
        let agreed = v.status.as_ref().is_some_and(|s| s.settings.check_updates);
        if let (true, Some(repository), Some(tag)) = (agreed, self.repository, self.updates.found())
        {
            let text = format!("{} {tag}", self.t("Nueva versión", "New version"));
            let link = RichText::new(text).size(theme::NOTE);
            ui.hyperlink_to(link, updates::page(repository, &tag));
        }
    }

    /// Its licence asks that people know what it is, where it comes from and that they can donate.
    pub fn cable_credit(&self, ui: &mut Ui) {
        let text = self.t(
            "VB-CABLE, donationware de VB-Audio",
            "VB-CABLE, donationware by VB-Audio",
        );
        ui.hyperlink_to(RichText::new(text).size(theme::NOTE), ORIGIN_URL);
    }

    fn headline(&self, ui: &mut Ui, v: &View) {
        let (title, text, tone) = match (&v.status, &v.error) {
            (Some(s), _) => self.describe(s),
            (None, None) => (self.t("Iniciando", "Starting"), "", Tone::Plain),
            (None, Some(_)) => (
                self.t("El motor no arranca", "The engine does not start"),
                self.t("Vuelve a instalar VoiceGG.", "Install VoiceGG again."),
                Tone::Fault,
            ),
        };
        let color = tone.color(palette(ui));
        ui.label(RichText::new(title).heading().color(color));
        if !text.is_empty() {
            note(ui, text);
        }
    }

    /// The button that solves the current problem, when there is one.
    fn remedy(&self, ui: &mut Ui, s: &Status, v: &View) {
        let wide = vec2(0.0, KEY);
        match s.state {
            S::ModelUnavailable => {
                ui.add_space(space::NEAR);
                self.included_model(ui);
                self.model_source(ui, v);
            }
            S::Stopped if s.model_missing => {
                ui.add_space(space::NEAR);
                let title = self.t("Falta el modelo de IA", "The AI model is missing");
                notice(ui, palette(ui).lamp, title, "", |ui| {
                    self.included_model(ui);
                    self.model_source(ui, v)
                });
            }
            S::InferenceError => {
                if key(ui, self.t("Reiniciar motor", "Restart engine"), wide).clicked() {
                    self.link.send(Request::RestartEngine);
                }
            }
            S::DeviceError => {
                let text = self.t("Abrir permisos de Windows", "Open Windows permissions");
                if key(ui, text, wide).clicked() {
                    open_settings("ms-settings:privacy-microphone");
                }
            }
            _ => {}
        }
    }

    fn microphone(&self, ui: &mut Ui, s: &Status, v: &View) {
        let auto = self.t("Automático", "Automatic");
        let chosen = match &s.settings.microphone {
            None => s.microphone.clone().unwrap_or_else(|| auto.into()),
            Some(id) => v
                .devices
                .iter()
                .find(|d| &d.id == id)
                .map(|d| d.name.clone())
                .or_else(|| s.microphone.clone())
                .unwrap_or_else(|| self.t("No conectado", "Not connected").into()),
        };
        let name = match s.settings.microphone {
            None if s.microphone.is_some() => self.t("Entrada (automático)", "Input (automatic)"),
            _ => self.t("Entrada", "Input"),
        };
        widgets::caption(ui, name, |ui| {
            if s.clipped {
                let color = palette(ui).fault;
                let text = self.t("Satura: baja el micro", "Clipping: lower the mic");
                let link = egui::Link::new(RichText::new(text).size(theme::NOTE).color(color));
                let why = self.t(
                        "Tu voz ya llega distorsionada y ningún efecto puede arreglarlo. Baja el volumen del micrófono en Windows.",
                        "Your voice already arrives distorted and no effect can fix it. Lower the microphone volume in Windows.",
                    );
                if ui.add(link).on_hover_text(why).clicked() {
                    open_settings("ms-settings:sound");
                }
            } else {
                peak(ui, v.trace.iter().map(|t| t.0));
            }
        });
        let r = egui::ComboBox::from_id_salt("microphone")
            .selected_text(chosen.as_str())
            .width(ui.available_width())
            .truncate()
            .height(10.0 * KEY)
            .show_ui(ui, |ui| {
                let p = palette(ui);
                ui.visuals_mut().selection.bg_fill = p.bed;
                ui.visuals_mut().selection.stroke.color = p.ink;
                if ui
                    .selectable_label(s.settings.microphone.is_none(), auto)
                    .clicked()
                {
                    self.link.send(Request::SetMicrophone(None));
                }
                for d in &v.devices {
                    let selected = s.settings.microphone.as_ref() == Some(&d.id);
                    if ui.selectable_label(selected, &d.name).clicked() {
                        self.link.send(Request::SetMicrophone(Some(d.id.clone())));
                    }
                }
            })
            .response;
        r.widget_info(|| {
            let name = format!("{}: {chosen}", self.t("Micrófono", "Microphone"));
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name)
        });
        widgets::focus_ring(ui, &r);
        r.on_hover_text(chosen);
    }

    /// Where the voice goes, or the offer to create that destination.
    fn destination(&mut self, ui: &mut Ui, s: &Status, v: &View) {
        if let Some(name) = s.virtual_microphone.as_ref().or(s.cable.as_ref()) {
            let about = self.t(
                "Salida: elige este micrófono en Discord",
                "Output: choose this microphone in Discord",
            );
            widgets::caption(ui, about, |ui| peak(ui, v.trace.iter().map(|t| t.1)));
            let live = s.virtual_microphone.is_some() && s.state == S::Processing;
            let p = palette(ui);
            let text = RichText::new(name)
                .font(theme::strong(theme::BODY))
                .color(if live { p.clear } else { p.ink });
            ui.add(egui::Label::new(text).truncate());
            if s.cable_shared {
                ui.add_space(space::NEAR);
                notice(
                    ui,
                    p.lamp,
                    self.t(
                        "Tu voz podría oírse doble",
                        "Your voice could be heard twice",
                    ),
                    self.t(
                        "Otra app usa el cable. Pasa al compartir pantalla con sonido.",
                        "Another app is using the cable. It happens when sharing sound.",
                    ),
                    |_| {},
                );
            }
            return;
        }
        let lamp = palette(ui).lamp;
        let restart = |ui: &mut Ui, app: &Self| {
            notice(
                ui,
                lamp,
                app.t("Reinicia el PC para terminar", "Restart the PC to finish"),
                app.t(
                    "El micrófono virtual ya está instalado.",
                    "The virtual microphone is installed.",
                ),
                |_| {},
            );
        };
        let detail = match self.setup.state() {
            setup::State::Working(step) => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(16.0).color(palette(ui).clear));
                    ui.label(match step {
                        Step::Downloading => self.t("Descargando VB-CABLE", "Downloading VB-CABLE"),
                        Step::Installing => {
                            self.t("Acepta el permiso de Windows", "Accept the Windows prompt")
                        }
                        Step::Checking => self.t("Comprobando", "Checking"),
                    });
                });
                return;
            }
            setup::State::Done(Outcome::RestartNeeded | Outcome::Ready) => {
                return restart(ui, self);
            }
            setup::State::Done(Outcome::Failed(e)) => e,
            setup::State::Done(Outcome::Cancelled) => self
                .t(
                    "Cancelaste la instalación.",
                    "You cancelled the installation.",
                )
                .into(),
            setup::State::Idle => self
                .t(
                    "Es lo que Discord usará para oírte. Se instala una sola vez.",
                    "It is what Discord uses to hear you. You install it once.",
                )
                .into(),
        };
        let title = self.t(
            "Falta el micrófono virtual",
            "The virtual microphone is missing",
        );
        notice(ui, lamp, title, &detail, |ui| {
            let text = self.t("Instalar micrófono virtual", "Install virtual microphone");
            if key(ui, text, vec2(0.0, KEY)).clicked() {
                self.setup.start(ui.ctx().clone());
            }
            note(
                ui,
                self.t(
                    "Usa VB-CABLE, de VB-Audio. Al instalarlo aceptas su licencia.",
                    "Uses VB-CABLE by VB-Audio. Installing it accepts its license.",
                ),
            );
            let link = RichText::new(self.t("Leer la licencia", "Read the license"));
            ui.hyperlink_to(link.size(theme::NOTE), LICENSE_URL);
            self.cable_credit(ui);
        });
    }

    /// Without the Sonar file, one press is enough: an open model comes with the app.
    fn included_model(&self, ui: &mut Ui) {
        let text = self.t("Usar FastEnhancer, incluido", "Use FastEnhancer, included");
        if key(ui, text, vec2(ui.available_width(), KEY)).clicked() {
            self.link.send(Request::SetCleaner("fast-m".into()));
        }
    }

    /// Where to get the AI model: from SteelSeries GG on this PC, or from a file.
    pub fn model_source(&self, ui: &mut Ui, v: &View) {
        let working = v.import == Import::Working;
        let wide = vec2((ui.available_width() * 0.6).round(), KEY);
        ui.add_enabled_ui(!working, |ui| {
            ui.horizontal(|ui| {
                let text = self.t("Importar de SteelSeries", "Import from SteelSeries");
                if key(ui, text, wide).clicked() {
                    self.link.send(Request::ImportModel(None));
                }
                let rest = vec2(ui.available_width(), KEY);
                if key(ui, self.t("Elegir archivo", "Choose file"), rest).clicked() {
                    let title = self.t("Elige Sonar.APO.dll", "Choose Sonar.APO.dll");
                    self.link.choose_model(title);
                }
            });
        });
        match &v.import {
            Import::Idle => {}
            Import::Working => note(ui, self.t("Comprobando el archivo", "Checking the file")),
            Import::Done => {
                let color = palette(ui).clear;
                let text = self.t("Modelo importado y en uso", "Model imported and in use");
                ui.label(RichText::new(text).size(theme::NOTE).color(color));
            }
            Import::Failed(code) => {
                let text = match code.as_str() {
                    "not_installed" => self.t(
                        "No encuentro SteelSeries GG en este PC. Instálalo con Sonar o elige el archivo.",
                        "SteelSeries GG is not on this PC. Install it with Sonar or choose the file.",
                    ),
                    "incompatible" => self.t(
                        "Ese archivo no contiene un modelo compatible. Busca Sonar.APO.dll.",
                        "That file has no compatible model. Look for Sonar.APO.dll.",
                    ),
                    "not_saved" => self.t(
                        "No se pudo guardar la copia. Comprueba el espacio en disco.",
                        "The copy could not be saved. Check your disk space.",
                    ),
                    _ => self.t("No se puede leer ese archivo.", "That file cannot be read."),
                };
                let color = palette(ui).fault;
                ui.label(RichText::new(text).size(theme::NOTE).color(color));
            }
        }
    }

    /// Windows plays PC sound into the cable: the user hears nothing. Fixed with one click.
    fn wrong_speaker(&self, ui: &mut Ui, outputs: &[Endpoint]) {
        notice(
            ui,
            palette(ui).fault,
            self.t(
                "El sonido del PC va al cable",
                "PC sound is going to the cable",
            ),
            self.t(
                "No lo oyes tú y se cuela en tu micro. ¿Por dónde quieres oírlo?",
                "You cannot hear it and it leaks into your mic. Where should it play?",
            ),
            |ui| {
                let list = egui::ScrollArea::vertical()
                    .id_salt("speakers")
                    .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                    .max_height(3.5 * KEY);
                list.show(ui, |ui| {
                    // Real speakers first; virtual ones are rarely the answer.
                    let (real, others): (Vec<_>, Vec<_>) =
                        outputs.iter().partition(|d| !d.is_virtual);
                    for d in real.into_iter().chain(others) {
                        if key(ui, &d.name, vec2(ui.available_width(), KEY)).clicked() {
                            use_speaker(d.id.clone());
                        }
                    }
                });
            },
        );
    }

    fn cleaning(&mut self, ui: &mut Ui, s: &Status) {
        self.model(ui, s);
        ui.add_space(space::NEAR);
        let original = s.settings.bypass();
        let options = [self.t("Con IA", "With AI"), self.t("Sin IA", "Without AI")];
        let name = self.t("Limpieza de ruido", "Noise removal");
        match widgets::choice(ui, name, &options, original as usize) {
            Some(0) => {
                self.link.send(Request::SetSuppression(true));
                if s.settings.intensity == 0 {
                    self.link.send(Request::SetIntensity(100));
                }
            }
            Some(_) => self.link.send(Request::SetSuppression(false)),
            None => {}
        }
        ui.add_space(space::NEAR);
        let mut k = self.dragging.unwrap_or(s.settings.intensity);
        let name = self.t("Intensidad", "Strength");
        ui.add_enabled_ui(s.settings.suppression, |ui| {
            ui.horizontal(|ui| {
                ui.label(name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{k} %")).font(theme::strong(theme::VALUE)));
                });
            });
            ui.spacing_mut().slider_width = ui.available_width();
            ui.spacing_mut().interact_size.y = 22.0;
            let p = palette(ui);
            ui.visuals_mut().widgets.inactive.bg_fill = p.edge; // the rail
            let r = ui.add(egui::Slider::new(&mut k, 0..=100).show_value(false));
            r.widget_info(|| egui::WidgetInfo::slider(true, f64::from(k), name));
            widgets::focus_ring(ui, &r);
            if r.changed() {
                self.dragging = Some(k);
                self.link.send(Request::SetIntensity(k));
            } else if !r.dragged() && s.settings.intensity == k {
                self.dragging = None;
            }
        });
        ui.add_space(space::NEAR);
        let half = vec2((ui.available_width() - space::NEAR) / 2.0, KEY);
        ui.horizontal(|ui| {
            self.hear_key(ui, s, half);
            let changed = s.settings.sound != Default::default();
            let text = self.t("Efectos de voz", "Voice effects");
            let kind = if changed {
                Kind::Lit
            } else {
                Kind::Plain(palette(ui).clear)
            };
            if action(ui, Icon::Settings, text, half, kind).clicked() {
                self.page = Page::Sound;
            }
        });
        self.hear_notes(ui, s);
    }

    /// Live: the strength and the clean/original choice can be judged by ear while moving them.
    pub fn hear_key(&self, ui: &mut Ui, s: &Status, size: egui::Vec2) {
        let text = if s.listening {
            self.t("Dejar de oírme", "Stop hearing me")
        } else {
            self.t("Escucharme", "Hear myself")
        };
        let open = matches!(s.state, S::Processing | S::Bypass | S::Muted);
        ui.add_enabled_ui(open || s.listening, |ui| {
            let kind = if s.listening {
                Kind::Lit
            } else {
                Kind::Plain(palette(ui).clear)
            };
            if action(ui, Icon::Headphones, text, size, kind).clicked() {
                self.link.send(Request::SetListening(!s.listening));
            }
        });
    }

    pub fn hear_notes(&self, ui: &mut Ui, s: &Status) {
        if s.listening {
            note(
                ui,
                self.t(
                    "Si compartes pantalla con sonido, se oirá doble.",
                    "If you share your screen with sound, it is heard twice.",
                ),
            );
        } else if s.listening_failed {
            let color = palette(ui).lamp;
            let text = self.t(
                "No se puede reproducir. Revisa que Windows suene por tus audífonos.",
                "Cannot play. Check that Windows plays through your headphones.",
            );
            ui.label(RichText::new(text).size(theme::NOTE).color(color));
        }
    }

    /// The horizon, with the readings spoken for screen readers.
    fn show_trace(&self, ui: &mut Ui, s: &Status, v: &View) {
        let db = |x: f32| 20.0 * x.max(1e-3).log10();
        let name = format!(
            "{} {:.0} dB, {} {:.0} dB",
            self.t("Entrada", "Input"),
            db(s.level_in),
            self.t("Salida", "Output"),
            db(s.level_out)
        );
        let p = palette(ui);
        let out = if s.state == S::Bypass {
            p.lamp
        } else {
            p.clear
        };
        trace::show(ui, &v.trace, out, self.trace_height, &name);
    }

    /// Always in the same place, whatever the state.
    fn footer(&self, ui: &mut Ui, s: &Status) {
        let width = ui.available_width();
        if !s.settings.enabled {
            let (text, wide) = (self.t("Encender", "Turn on"), vec2(width, MAIN_KEY));
            if action(ui, Icon::Power, text, wide, Kind::Main).clicked() {
                self.link.send(Request::SetEnabled(true));
            }
            return;
        }
        ui.horizontal(|ui| {
            let half = vec2((width - space::NEAR) / 2.0, MAIN_KEY);
            let p = palette(ui);
            let (icon, text, kind) = if s.muted {
                let text = self.t("Quitar silencio", "Unmute");
                (Icon::Microphone, text, Kind::Main)
            } else {
                let text = self.t("Silenciar", "Mute");
                (Icon::MicrophoneOff, text, Kind::Plain(p.lamp))
            };
            let mut about = String::from(self.t(
                "VoiceGG sigue encendido y nadie te oye.",
                "VoiceGG stays on and nobody hears you.",
            ));
            if !s.settings.mute_key.is_empty() && !s.mute_key_taken {
                about = format!("{}\n{about}", s.settings.mute_key);
            }
            let r = action(ui, icon, text, half, kind).on_hover_text(about);
            if r.clicked() {
                self.link.send(Request::SetMuted(!s.muted));
            }
            let text = self.t("Apagar", "Turn off");
            let r = action(ui, Icon::Power, text, half, Kind::Plain(p.fault));
            let about = self.t(
                "Suelta el micrófono y deja de usar CPU. Nadie te oye.",
                "Releases the microphone and stops using CPU. Nobody hears you.",
            );
            if r.on_hover_text(about).clicked() {
                self.link.send(Request::SetEnabled(false));
            }
        });
    }

    pub fn home(&mut self, ui: &mut Ui, v: &View) {
        let bench = egui::Frame::new().fill(palette(ui).bench);
        egui::CentralPanel::default().frame(bench).show(ui, |ui| {
            let mut bottom = ui.max_rect();
            bottom.min.y = bottom.max.y - MAIN_KEY - 2.0 * space::MARGIN;
            let room = bottom.top() - ui.max_rect().top();
            let shown = egui::ScrollArea::vertical()
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                .max_height(room)
                .show(ui, |ui| {
                    ui.add_space(space::NEAR);
                    inset(ui, |ui| {
                        self.header(ui, v);
                        ui.add_space(space::NEAR);
                        self.headline(ui, v);
                    });
                    let Some(s) = &v.status else { return };
                    inset(ui, |ui| {
                        self.remedy(ui, s, v);
                        if s.cable_is_speaker {
                            ui.add_space(space::NEAR);
                            self.wrong_speaker(ui, &v.outputs);
                        }
                        ui.add_space(space::GROUP - space::TIGHT);
                        self.microphone(ui, s, v);
                        ui.add_space(space::NEAR);
                    });
                    self.show_trace(ui, s, v);
                    inset(ui, |ui| {
                        ui.add_space(space::NEAR);
                        self.destination(ui, s, v);
                        ui.add_space(space::GROUP);
                        self.cleaning(ui, s);
                    });
                });
            // Whatever is on the page, the trace takes what is left, so nothing has to scroll.
            let left = room - shown.content_size.y;
            let tall = (self.trace_height + left)
                .clamp(trace::SHORT, trace::TALL)
                .floor();
            if v.status.is_some() && (tall - self.trace_height).abs() >= 1.0 {
                self.trace_height = tall;
                ui.ctx().request_discard("trace height");
            }
            // Drawn last so Tab follows the reading order.
            if let Some(s) = &v.status {
                let place = egui::UiBuilder::new().max_rect(bottom.shrink(space::MARGIN));
                ui.scope_builder(place, |ui| self.footer(ui, s));
            }
        });
    }
}

/// Loudest reading of the last second, as every audio program writes it.
fn peak(ui: &mut Ui, readings: impl DoubleEndedIterator<Item = f32>) {
    let loudest = readings.rev().take(20).fold(0.0, f32::max);
    if loudest > 0.0 {
        let db = (20.0 * loudest.log10()).max(-60.0);
        note(ui, format!("{db:.0} dBFS").replace('-', "\u{2212}"));
    }
}

/// The logo, with what crosses the line in the accent colour.
fn paint_mark(ui: &Ui, center: egui::Pos2, glyph: Glyph) {
    let p = palette(ui);
    let below = match glyph {
        Glyph::Clean => [0.0, 6.0, 0.0],
        Glyph::Original => [4.0, 6.0, 4.0],
        Glyph::Silent => [0.0; 3],
    };
    for (i, (up, down)) in [5.0, 9.0, 6.0].into_iter().zip(below).enumerate() {
        let x = center.x - 7.5 + 6.0 * i as f32;
        let line = center.y + 2.0;
        let bar = |y: f32, h: f32| egui::Rect::from_min_size((x, y).into(), vec2(3.0, h));
        ui.painter()
            .rect_filled(bar(line - 1.5 - up, up), 0.5, p.ink);
        ui.painter()
            .rect_filled(bar(line + 1.5, down), 0.5, p.clear);
    }
    let line = center.y + 2.0;
    let edge = Stroke::new(1.0, p.raw);
    ui.painter()
        .hline(center.x - 10.0..=center.x + 10.5, line, edge);
}
