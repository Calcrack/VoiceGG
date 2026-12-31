//! What the tray icon shows and does. The engine owns it because it outlives the window.
use crate::App;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, atomic::Ordering::Relaxed};
use voicegg_core::icon::{self, Glyph};
use voicegg_core::protocol::Request;
use voicegg_core::shortcut::Shortcut;
use voicegg_core::state::EngineState as S;
use voicegg_windows::{devices, spanish, startup, tray};

const OPEN: u32 = 1;
const MUTE: u32 = 2;
const POWER: u32 = 3;
const RESTART: u32 = 4;
const QUIT: u32 = 5;
const SUPPRESSION: u32 = 6;
const SETTINGS: u32 = 7;

pub struct Tray {
    app: Arc<Mutex<App>>,
    quit: Receiver<()>,
    es: bool,
    leaving: bool,
    ticks: u32,
    microphone: Option<String>,
    /// Windows can give the cable its old bracket back after a restart. Put right once.
    renamed: bool,
}

impl Tray {
    pub fn new(app: Arc<Mutex<App>>, quit: Receiver<()>) -> Self {
        let microphone = devices::default_microphone().ok();
        let mut this = Self {
            app,
            quit,
            es: spanish(),
            leaving: false,
            ticks: 0,
            renamed: false,
            microphone,
        };
        this.check_devices();
        this
    }

    fn app(&self) -> MutexGuard<'_, App> {
        self.app.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        let spanish = match self.app().settings.language.as_str() {
            "es" => true,
            "en" => false,
            _ => self.es,
        };
        if spanish { es } else { en }
    }

    fn check_devices(&mut self) {
        let cable = devices::cable().ok().flatten();
        let speaker = cable
            .as_ref()
            .is_some_and(|c| devices::is_default_output(&c.playback));
        let now = devices::default_microphone().ok();
        let changed = now != self.microphone;
        self.microphone.clone_from(&now);
        let ours = cable
            .as_ref()
            .is_some_and(|c| devices::lost_brackets(&c.name));
        let rename = ours && !std::mem::replace(&mut self.renamed, true);
        let mut app = self.app();
        let mut t = app.engine.shared.text();
        t.cable_is_microphone = cable
            .as_ref()
            .is_some_and(|c| Some(&c.microphone) == now.as_ref());
        t.cable_installed = cable.map(|c| c.name);
        t.cable_is_speaker = speaker;
        drop(t);
        app.engine.tidy();
        if rename && let Ok(name) = devices::name_cable() {
            app.engine.shared.text().cable_installed = Some(name);
        }
        // Task Manager can change it too, so the registry is the truth.
        app.settings.start_with_windows = startup::enabled(&crate::startup_name());

        // Follow the default microphone only when the user did not choose one.
        if changed && app.settings.enabled && app.settings.microphone.is_none() {
            app.engine.reopen();
        }
    }
}

fn open_window(page: &[&str]) {
    if tray::focus("VoiceGG") {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe.with_file_name("VoiceGG.exe"))
            .args(page)
            .spawn();
    }
}

impl tray::Handler for Tray {
    fn look(&self) -> tray::Look {
        let (state, wrong_speaker) = {
            let app = self.app();
            let wrong = app.engine.shared.text().cable_is_speaker;
            (app.engine.shared.state(), wrong)
        };
        const CLEAR: [u8; 3] = [0x7f, 0xd6, 0xc2];
        const AMBER: [u8; 3] = [0xf2, 0xb6, 0x5c];
        const GRAY: [u8; 3] = [0xa2, 0xac, 0xaa];
        let (color, text) = match state {
            S::Processing => (CLEAR, self.t("limpiando tu voz", "cleaning your voice")),
            S::Stopped => (GRAY, self.t("apagado", "off")),
            S::Muted => (AMBER, self.t("silenciado", "muted")),
            S::Bypass => (AMBER, self.t("voz sin limpiar", "voice not cleaned")),
            S::Initializing | S::Ready => (GRAY, self.t("preparando…", "getting ready…")),
            _ => (
                AMBER,
                self.t("necesita atención, ábrelo", "needs attention, open it"),
            ),
        };
        const INK: [u8; 3] = [0x0a, 0x1f, 0x1b];
        let glyph = match state {
            S::Processing => Glyph::Clean,
            S::Bypass => Glyph::Original,
            _ => Glyph::Silent,
        };
        let (color, text) = if wrong_speaker {
            (
                AMBER,
                self.t(
                    "el sonido del PC va al cable",
                    "PC sound is going to the cable",
                ),
            )
        } else {
            (color, text)
        };
        tray::Look {
            rgba: icon::rgba(32, color, INK, glyph),
            tip: format!("VoiceGG: {text}"),
        }
    }

    fn menu(&self) -> Vec<Option<tray::Item>> {
        let (on, muted, original) = {
            let app = self.app();
            let muted = app.engine.shared.muted.load(Relaxed);
            (app.settings.enabled, muted, app.settings.bypass())
        };
        let item = |text, command| Some(tray::Item { text, command });
        let mut m = vec![item(self.t("Abrir VoiceGG", "Open VoiceGG"), OPEN), None];
        if on {
            m.push(item(
                match muted {
                    true => self.t("Quitar silencio", "Unmute"),
                    false => self.t("Silenciar micrófono", "Mute microphone"),
                },
                MUTE,
            ));
            m.push(item(
                match original {
                    true => self.t("Limpiar con IA", "Clean with AI"),
                    false => self.t("Sin IA", "Without AI"),
                },
                SUPPRESSION,
            ));
        }
        m.push(item(
            if on {
                self.t("Apagar", "Turn off")
            } else {
                self.t("Encender", "Turn on")
            },
            POWER,
        ));
        if on {
            m.push(item(self.t("Reiniciar motor", "Restart engine"), RESTART));
        }
        m.extend([
            None,
            item(self.t("Ajustes", "Settings"), SETTINGS),
            item(self.t("Salir por completo", "Quit completely"), QUIT),
        ]);
        m
    }

    fn command(&mut self, command: u32) {
        let mut app = self.app();
        let request = match command {
            MUTE => Request::SetMuted(!app.engine.shared.muted.load(Relaxed)),
            POWER => Request::SetEnabled(!app.settings.enabled),
            RESTART => Request::RestartEngine,
            QUIT => {
                drop(app);
                self.leaving = true;
                tray::close("VoiceGG"); // an open window would start the engine again
                return;
            }
            SUPPRESSION => {
                let original = app.settings.bypass();
                if original && app.settings.intensity == 0 {
                    app.handle(Request::SetIntensity(100));
                }
                Request::SetSuppression(original)
            }
            SETTINGS => {
                app.settings_requests += 1;
                return open_window(&["--settings"]);
            }
            _ => return open_window(&[]),
        };
        app.handle(request);
    }

    fn resumed(&mut self) {
        let app = self.app();
        if app.settings.enabled {
            app.engine.reopen();
        }
    }

    /// Only while VoiceGG is on: the rest of the time the combination belongs to other programs.
    fn shortcut(&self) -> Option<Shortcut> {
        let app = self.app();
        let key = &app.settings.mute_key;
        app.settings.enabled.then(|| Shortcut::parse(key)).flatten()
    }

    fn shortcut_taken(&mut self, taken: bool) {
        self.app().mute_key_taken = taken;
    }

    fn shortcut_pressed(&mut self) {
        self.command(MUTE);
    }

    fn tick(&mut self) -> bool {
        self.ticks += 1;
        let app = self.app();
        // The window closed: nobody could turn it off, and screen sharing would pick it up.
        if app.engine.shared.monitor.on.load(Relaxed) && app.seen.elapsed().as_secs() >= 3 {
            app.engine.listen(false);
        }
        drop(app);
        if self.ticks.is_multiple_of(8) {
            self.check_devices();
        }
        !self.leaving && matches!(self.quit.try_recv(), Err(TryRecvError::Empty))
    }
}
