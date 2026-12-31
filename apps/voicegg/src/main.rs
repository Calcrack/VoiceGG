//! VoiceGG window. It only talks to the engine: closing it never interrupts the audio.
#![windows_subsystem = "windows"]
mod home;
mod link;
mod models;

mod settings;
mod setup;
mod sound;
#[cfg(test)]
mod tests;
mod theme;
mod trace;
mod updates;
mod widgets;

use eframe::egui::{self, ThemePreference};
use link::{Link, View, Watch};
use voicegg_core::icon::{self, Glyph};
use voicegg_core::protocol::Request;
use voicegg_core::sound::Sound;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Settings,
    Sound,
}

struct App {
    link: Link,
    setup: setup::Setup,
    page: Page,
    /// Windows is in Spanish; used while the language setting is "system".
    spanish: bool,
    es: bool,
    /// Slider position while dragging, so the engine's echo does not fight the hand.
    dragging: Option<u8>,
    monitor_volume: Option<u8>,
    /// The same for the finishing touches.
    draft: Option<Sound>,
    /// Waiting for the user to press the new mute combination.
    choosing_key: bool,
    /// Part of the settings page being shown.
    tab: settings::Tab,
    /// The trace gives up height before anything has to scroll.
    trace_height: f32,
    /// Last request from the tray to show the settings page.
    asked: Option<u32>,
    updates: updates::Updates,
    /// Where new versions are published. `None` hides everything about them.
    repository: Option<&'static str>,
}

impl App {
    fn new(link: Link, spanish: bool) -> Self {
        Self {
            link,
            setup: Default::default(),
            page: Page::Home,
            spanish,
            es: spanish,
            dragging: None,
            monitor_volume: None,
            draft: None,
            choosing_key: false,
            tab: settings::Tab::General,
            trace_height: trace::TALL,
            asked: None,
            updates: Default::default(),
            repository: updates::REPOSITORY,
        }
    }

    fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        if self.es { es } else { en }
    }

    /// Theme and language live in the engine's settings, so the tray follows them too.
    fn follow_settings(&mut self, ctx: &egui::Context, v: &View) {
        let Some(s) = &v.status else { return };
        self.es = match s.settings.language.as_str() {
            "es" => true,
            "en" => false,
            _ => self.spanish,
        };
        let wanted = match s.settings.theme.as_str() {
            "light" => ThemePreference::Light,
            "dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        };
        if ctx.options(|o| o.theme_preference) != wanted {
            ctx.set_theme(wanted);
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match wanted {
                ThemePreference::Light => egui::SystemTheme::Light,
                ThemePreference::Dark => egui::SystemTheme::Dark,
                ThemePreference::System => egui::SystemTheme::SystemDefault,
            }));
        }
    }

    fn screen(&mut self, ui: &mut egui::Ui) {
        let unseen = ui.input(|i| {
            let w = i.viewport();
            w.minimized.unwrap_or(false) || w.occluded.unwrap_or(false)
        });
        self.link.watch(match (unseen, self.page) {
            (true, _) => Watch::Nothing,
            (false, Page::Home) => Watch::Levels,
            (false, Page::Settings | Page::Sound) => Watch::Facts,
        });
        let view = self.link.view();
        self.follow_settings(ui.ctx(), &view);
        if let Some(s) = &view.status {
            let before = self.asked.replace(s.settings_requests);
            if before.is_some_and(|b| b != s.settings_requests) {
                self.page = Page::Settings;
            }
        }
        let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()));
        if let Some(file) = dropped {
            self.link.send(Request::ImportModel(Some(
                file.to_string_lossy().into_owned(),
            )));
            self.tab = settings::Tab::Audio;
            self.page = Page::Settings;
        }

        if let (Some(s), Some(repository)) = (&view.status, self.repository)
            && s.settings.check_updates
        {
            self.updates.check(repository, ui.ctx());
        }
        match self.page {
            Page::Home => self.home(ui, &view),
            Page::Settings => self.settings(ui, &view),
            Page::Sound => self.sound(ui, &view),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.screen(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.link.finish();
    }
}

fn main() -> eframe::Result {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    if has("--background") {
        let _ = link::launch(); // start with Windows: only the engine
        return Ok(());
    }
    if has("--quit") {
        link::quit_everything(); // the installer, before replacing or removing files
        return Ok(());
    }
    let test_copy = std::env::var_os("VOICEGG_INSTANCE").is_some();
    if !test_copy && voicegg_windows::tray::focus("VoiceGG") {
        return Ok(()); // already open
    }
    let rgb = |c: egui::Color32| [c.r(), c.g(), c.b()];
    let icon = egui::IconData {
        rgba: icon::rgba(
            64,
            rgb(theme::DARK.clear),
            rgb(theme::DARK.on_clear),
            Glyph::Clean,
        ),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([380.0, 676.0])
            .with_min_inner_size([340.0, 420.0])
            .with_maximize_button(false)
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "VoiceGG",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            let link = Link::start(cc.egui_ctx.clone());
            let mut app = App::new(link, voicegg_windows::spanish());
            if has("--settings") {
                app.page = Page::Settings;
            }
            Ok(Box::new(app))
        }),
    )
}
