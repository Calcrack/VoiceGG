//! The window without a window: no engine, no microphone, no files.
use crate::link::{Link, View};
use crate::settings::Tab;
use crate::{App, Page, theme, trace};
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use voicegg_core::config::Settings;
use voicegg_core::protocol::{Microphone, Request, Status, VERSION};
use voicegg_core::sound::Sound;
use voicegg_core::state::EngineState as S;
use voicegg_windows::devices::Endpoint;

const MIC: &str = "Micrófono (USB Microphone)";
const CABLE: &str = "VoiceGG - Microphone (VoiceGG)";

fn status(state: S) -> Status {
    let open = matches!(state, S::Processing | S::Bypass | S::Muted);
    Status {
        version: VERSION,
        state,
        muted: state == S::Muted,
        mute_key_taken: false,
        settings: Settings {
            enabled: state != S::Stopped,
            suppression: state != S::Bypass,
            cleaner: "sonar".into(),
            ..Default::default()
        },
        microphone: open.then(|| MIC.into()),
        model: Some("ClearCast".into()),
        model_test_only: false,
        model_missing: state == S::ModelUnavailable,
        virtual_microphone: (state != S::Stopped).then(|| CABLE.into()),
        cable: Some(CABLE.into()),
        cable_is_speaker: false,
        cable_shared: false,
        cable_is_microphone: false,
        listening: false,
        listening_failed: false,
        settings_requests: 0,
        level_in: 0.1,
        level_out: 0.05,
        clipped: false,
        process_ms: if open { 1.1 } else { 0.0 },
        model_cpu: if open { 0.6 } else { 0.0 },
        discontinuities: 0,
        output_glitches: 0,
        cushion_ms: 25,
        delay_ms: 66,
        dropped_samples: 0,
        last_error: None,
    }
}

fn view(status: Status) -> View {
    let mic = |id: &str, name: &str| Microphone {
        id: id.into(),
        name: name.into(),
        default: false,
        is_virtual: false,
    };
    View {
        status: Some(status),
        devices: vec![mic("a", MIC), mic("b", "Headset (Realtek Audio)")],
        ..Default::default()
    }
}

/// The real window, plus the 8 points of margin the harness adds on each side.
const WINDOW: egui::Vec2 = vec2(396.0, 692.0);

type Window = Harness<'static, App>;

fn window(v: View, spanish: bool, size: egui::Vec2, scale: f32) -> (Window, Receiver<Request>) {
    let (link, sent) = Link::fixed(v);
    let mut ready = false;
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_max_steps(60)
        .build_ui_state(
            move |ui, app: &mut App| {
                // Fonts apply from the next frame, so the first one stays empty.
                if std::mem::replace(&mut ready, true) {
                    app.screen(ui);
                } else {
                    theme::install(ui.ctx());
                }
            },
            App::new(link, spanish),
        );
    h.run_steps(3);
    (h, sent)
}

fn open(state: S) -> (Window, Receiver<Request>) {
    window(view(status(state)), false, WINDOW, 1.0)
}

fn sent(rx: &Receiver<Request>) -> Vec<Request> {
    rx.try_iter().collect()
}

#[test]
fn main_actions_reach_the_engine() {
    for (state, button, expected) in [
        (S::Stopped, "Turn on", Request::SetEnabled(true)),
        (S::Processing, "Turn off", Request::SetEnabled(false)),
        (S::Processing, "Mute", Request::SetMuted(true)),
        (S::Muted, "Unmute", Request::SetMuted(false)),
        (
            S::Processing,
            "Noise removal: Without AI",
            Request::SetSuppression(false),
        ),
        (
            S::Bypass,
            "Noise removal: With AI",
            Request::SetSuppression(true),
        ),
        (S::InferenceError, "Restart engine", Request::RestartEngine),
    ] {
        let (mut h, rx) = open(state);
        h.get_by_label(button).click();
        h.run_steps(3);
        assert_eq!(sent(&rx), [expected], "{button}");
    }
}

#[test]
fn choosing_clean_voice_also_recovers_a_zero_strength() {
    let mut s = status(S::Bypass);
    s.settings.suppression = true;
    s.settings.intensity = 0;
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.get_by_label("Noise removal: With AI").click();
    h.run_steps(3);
    assert_eq!(
        sent(&rx),
        [Request::SetSuppression(true), Request::SetIntensity(100)]
    );
}

#[test]
fn microphone_can_be_chosen() {
    let (mut h, rx) = open(S::Processing);
    h.get_by_label_contains("Microphone: ").click();
    h.run_steps(4);
    h.get_by_label("Headset (Realtek Audio)").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetMicrophone(Some("b".into()))]);
}

#[test]
fn everything_works_from_the_keyboard() {
    let (mut h, rx) = open(S::Processing);
    h.key_press(Key::Tab);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(
        h.state().page == Page::Settings,
        "the first stop is Settings"
    );
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().page == Page::Home, "Escape goes back");
    // Settings, microphone, model, with, without, strength, hear, effects, mute, off: the reading order.
    let mut order = Vec::new();
    for stop in 0..10 {
        h.key_press(Key::Tab);
        h.run_steps(2);
        if [4, 8, 9].contains(&stop) {
            h.key_press(Key::Enter);
            h.run_steps(2);
            order.extend(sent(&rx));
        }
    }
    let expected = [
        Request::SetSuppression(false),
        Request::SetMuted(true),
        Request::SetEnabled(false),
    ];
    assert_eq!(order, expected);
    h.get_by_role(egui::accesskit::Role::Slider).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert!(
        matches!(sent(&rx)[..], [Request::SetIntensity(k)] if k < 100),
        "slider"
    );
}

#[test]
fn settings_change_theme_and_language() {
    // Tall enough to reach every section without scrolling.
    let (mut h, rx) = window(view(status(S::Processing)), false, vec2(396.0, 1200.0), 1.0);
    h.get_by_label("Settings").click();
    h.run_steps(3);
    for (label, r) in [
        ("Theme: Light", Request::SetTheme("light".into())),
        ("Language: Español", Request::SetLanguage("es".into())),
    ] {
        h.get_by_label(label).click();
        h.run_steps(3);
        assert_eq!(sent(&rx), [r]);
    }
    h.get_by_label("Section: About").click();
    h.run_steps(3);
    h.get_by_label("Restart engine").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::RestartEngine]);
}

#[test]
fn cleaner_can_be_chosen() {
    let (mut h, rx) = open(S::Processing);
    h.get_by_label("Model: SteelSeries Sonar").click();
    h.run_steps(4);
    h.get_by_label_contains("Loses the fewest whispers").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetCleaner("fast-m".into())]);
    let mut s = status(S::ModelUnavailable);
    s.model = None;
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.get_by_label("Use FastEnhancer, included").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetCleaner("fast-m".into())]);
}

#[test]
fn model_can_come_from_steelseries() {
    let mut s = status(S::ModelUnavailable);
    s.model = None;
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.get_by_label("Import from SteelSeries").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::ImportModel(None)]);
}

/// The back arrow reaches into the margin; the page must not follow it.
#[test]
fn settings_margins_are_equal() {
    let (mut h, _rx) = open(S::Processing);
    h.state_mut().tab = Tab::Audio;
    h.get_by_label("Settings").click();
    h.run_steps(3);
    let left = h.get_by_label("Import from SteelSeries").rect().left();
    let right = WINDOW.x - h.get_by_label("Choose file").rect().right();
    assert!((left - right).abs() < 1.5, "{left} {right}");
}

#[derive(Debug)]
struct Dropped(std::path::PathBuf);
impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("the window never reads it".into())
    }
}

#[test]
fn startup_switch_and_dropped_file() {
    let (mut h, rx) = open(S::Processing);
    h.get_by_label("Settings").click();
    h.run_steps(3);
    h.get_by_label("Start with Windows").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetStartWithWindows(true)]);
    h.key_press(Key::Escape);
    h.run_steps(3);
    let file = std::path::PathBuf::from(r"C:\x\Sonar.APO.dll");
    h.input_mut()
        .dropped_files
        .push(std::sync::Arc::new(Dropped(file)));
    h.run_steps(3);
    assert_eq!(
        sent(&rx),
        [Request::ImportModel(Some(r"C:\x\Sonar.APO.dll".into()))]
    );
    assert!(
        h.state().page == Page::Settings,
        "the result is shown there"
    );
}

#[test]
fn hearing_myself_is_a_live_toggle() {
    for (on, button) in [(false, "Hear myself"), (true, "Stop hearing me")] {
        let mut s = status(S::Processing);
        s.listening = on;
        let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
        h.get_by_label(button).click();
        h.run_steps(3);
        assert_eq!(sent(&rx), [Request::SetListening(!on)]);
        h.get_by_role(egui::accesskit::Role::Slider).focus();
        h.run_steps(2);
        h.key_press(Key::ArrowLeft);
        h.run_steps(3);
        assert!(
            matches!(sent(&rx)[..], [Request::SetIntensity(_)]),
            "strength still moves"
        );
    }
}

/// Nothing hides behind the footer or below the window, in either language.
#[test]
fn everything_fits_without_scrolling() {
    for spanish in [true, false] {
        for (listening, shared) in [(false, false), (true, false), (false, true)] {
            let mut s = status(S::Processing);
            (s.listening, s.cable_shared) = (listening, shared);
            let (mut h, _rx) = window(view(s), spanish, WINDOW, 1.0);
            h.run_steps(3);
            let last = match (spanish, listening) {
                (true, false) => "Escucharme",
                (true, true) => "Si compartes pantalla",
                (false, false) => "Hear myself",
                (false, true) => "If you share your screen",
            };
            let bottom = h.get_by_label_contains(last).rect().bottom();
            let footer = h.get_by_label(if spanish { "Silenciar" } else { "Mute" });
            assert!(bottom <= footer.rect().top(), "{last}: {bottom}");
            h.state_mut().page = Page::Sound;
            h.run_steps(3);
            let last = if spanish { "Restablecer" } else { "Reset" };
            let end = h.get_by_label(last).rect().bottom();
            assert!(end <= WINDOW.y - 16.0, "sound ends at {end}");
            h.state_mut().page = Page::Settings;
            for (tab, es, en) in [
                (Tab::General, "Idioma: English", "Language: English"),
                (Tab::Audio, "Elegir archivo", "Choose file"),
                (Tab::About, "no lo incluye", "does not include it"),
            ] {
                h.state_mut().tab = tab;
                h.run_steps(3);
                let last = if spanish { es } else { en };
                let end = h.get_by_label_contains(last).rect().bottom();
                assert!(end <= WINDOW.y - 16.0, "{last} ends at {end}");
            }
        }
    }
}

#[test]
fn finishing_touches_are_explained_and_sent_together() {
    let (mut h, rx) = open(S::Processing);
    h.get_by_label("Voice effects").click();
    h.run_steps(3);
    let mut s = Sound {
        compressor: 2,
        ..Default::default()
    };
    h.get_by_label("Compressor: Medium").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetSound(s)]);
    // The engine has not answered yet, and the first change must not be lost.
    s.low_cut = true;
    h.get_by_label("Remove thumps and rumble").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetSound(s)]);
    h.get_by_role_and_label(egui::accesskit::Role::Slider, "Body")
        .focus();
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    s.body = 1;
    assert_eq!(sent(&rx), [Request::SetSound(s)]);
    h.get_by_label("Reset").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetSound(Sound::default())]);
    // Only Sonar needs help with a quiet voice: the included models always have it.
    assert!(h.query_by_label_contains("Help the AI").is_some());
    let mut fast = status(S::Processing);
    fast.settings.cleaner = "fast-m".into();
    let (mut h, _rx) = window(view(fast), false, WINDOW, 1.0);
    h.state_mut().page = Page::Sound;
    h.run_steps(3);
    assert!(h.query_by_label_contains("Help the AI").is_none());
}

#[test]
fn profiles_are_starting_points_that_keep_the_volume() {
    let mut s = status(S::Processing);
    s.settings.sound.volume = -1;
    let gaming = s.settings.sound.profile(voicegg_core::sound::GAMING);
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.state_mut().page = Page::Sound;
    h.run_steps(3);
    h.get_by_label_contains("Only the AI");
    h.get_by_label("Profile: Gaming").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetSound(gaming)]);
    assert!(gaming.volume == -1 && gaming.soft_s);
    h.get_by_label("Soften S sounds").click();
    h.run_steps(3);
    h.get_by_label_contains("Your own settings");
}

#[test]
fn my_own_adjustments_come_back_after_trying_a_profile() {
    let mut s = status(S::Processing);
    let mine = Sound {
        body: 4,
        ..Default::default()
    };
    s.settings.my_sound = Some(mine);
    s.settings.sound = Sound {
        volume: 2,
        ..mine.profile(voicegg_core::sound::STREAM)
    };
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.state_mut().page = Page::Sound;
    h.run_steps(3);
    h.get_by_label("Profile: Mine").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetSound(Sound { volume: 2, ..mine })]);
}

#[test]
fn headphones_and_their_volume_are_the_users_own() {
    let mut v = view(status(S::Processing));
    v.outputs = vec![Endpoint {
        id: "h".into(),
        name: "Headset (Realtek Audio)".into(),
        default: false,
        is_virtual: false,
    }];
    let (mut h, rx) = window(v, false, WINDOW, 1.0);
    h.state_mut().page = Page::Settings;
    h.state_mut().tab = Tab::Audio;
    h.run_steps(3);
    h.get_by_label("Headphones: Windows output").click();
    h.run_steps(4);
    h.get_by_label("Headset (Realtek Audio)").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetMonitorOutput(Some("h".into()))]);
    h.get_by_role(egui::accesskit::Role::Slider).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert!(matches!(sent(&rx)[..], [Request::SetMonitorVolume(k)] if k < 100));
}

#[test]
fn the_name_to_choose_in_discord_is_shown() {
    let (h, _rx) = open(S::Processing);
    h.get_by_label(CABLE);
}

#[test]
fn a_distorted_microphone_is_said() {
    let mut s = status(S::Processing);
    let (h, _rx) = window(view(s.clone()), false, WINDOW, 1.0);
    assert!(h.query_by_label_contains("Clipping").is_none());
    s.clipped = true;
    let (h, _rx) = window(view(s), false, WINDOW, 1.0);
    h.get_by_label_contains("Clipping");
}

#[test]
fn the_mute_shortcut_can_be_changed() {
    let start = || {
        let (mut h, rx) = open(S::Processing);
        h.state_mut().page = Page::Settings;
        h.run_steps(3);
        h.get_by_label("Mute shortcut: Ctrl+Alt+M").click();
        h.run_steps(3);
        h.get_by_label("Mute shortcut: Press the keys");
        (h, rx)
    };
    let (mut h, rx) = start();
    h.key_press(Key::K); // alone it would get in the way of typing
    h.run_steps(3);
    assert!(sent(&rx).is_empty() && h.state().choosing_key);
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::SHIFT, Key::K);
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetMuteKey("Ctrl+Shift+K".into())]);
    assert!(!h.state().choosing_key);
    let (mut h, rx) = start();
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(sent(&rx).is_empty() && h.state().page == Page::Settings);
    let (mut h, rx) = start();
    h.key_press(Key::Backspace);
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::SetMuteKey(String::new())]);
}

#[test]
fn the_cable_can_be_named() {
    let mut s = status(S::Processing);
    s.cable = Some("CABLE Output (VB-Audio Virtual Cable)".into());
    let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
    h.state_mut().page = Page::Settings;
    h.state_mut().tab = Tab::Audio;
    h.run_steps(3);
    h.get_by_label("Rename").click();
    h.run_steps(3);
    assert_eq!(sent(&rx), [Request::NameCable]);
}

/// Off by default, absent without a repository, and the notice appears only with consent.
#[test]
fn new_versions_need_consent() {
    for (repository, agreed) in [(None, true), (Some("a/b"), false), (Some("a/b"), true)] {
        let mut s = status(S::Processing);
        assert!(!s.settings.check_updates);
        s.settings.check_updates = agreed;
        let (mut h, rx) = window(view(s), false, WINDOW, 1.0);
        h.state_mut().repository = repository;
        h.state_mut().updates = crate::updates::Updates::pretend("v9.0.0");
        h.run_steps(3);
        let shown = h.query_by_label_contains("New version v9.0.0").is_some();
        assert_eq!(shown, repository.is_some() && agreed);
        h.state_mut().page = Page::Settings;
        h.run_steps(3);
        let end = h.get_by_label("Language: English").rect().bottom();
        assert!(end <= WINDOW.y - 16.0, "settings end at {end}");
        match (h.query_by_label_contains("Tell me about new"), repository) {
            (Some(switch), Some(_)) => switch.click(),
            (None, None) => continue,
            _ => panic!("the option follows the repository"),
        }
        h.run_steps(3);
        assert_eq!(sent(&rx), [Request::SetCheckUpdates(!agreed)]);
    }
}

/// An idle window must not keep drawing.
#[test]
fn rests_when_nothing_changes() {
    for state in [
        S::Stopped,
        S::Processing,
        S::Reconnecting,
        S::ModelUnavailable,
    ] {
        let (mut h, _rx) = open(state);
        h.run(); // panics if repaints never stop
    }
}

fn readings() -> VecDeque<(f32, f32)> {
    // Peaks of a real noisy recording and of what the model returned for it: "in out" per line.
    let text = std::env::var("VOICEGG_TRACE")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok());
    text.unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .take(trace::KEEP)
        .collect()
}

/// Renders every state for review:
/// `VOICEGG_SHOTS=dir cargo test -p voicegg render -- --ignored`
#[test]
#[ignore = "writes PNG files; needs a graphics adapter"]
fn render_for_review() {
    let Some(dir) = std::env::var_os("VOICEGG_SHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let live = readings();
    let muted: VecDeque<_> = live.iter().map(|t| (t.0, 0.0)).collect();
    let same: VecDeque<_> = live.iter().map(|t| (t.0, t.0)).collect();
    let make = |state, trace: &VecDeque<(f32, f32)>| View {
        trace: trace.clone(),
        ..view(status(state))
    };
    let none = VecDeque::new();
    let edit = |state, f: &dyn Fn(&mut View)| {
        let mut v = make(state, &none);
        f(&mut v);
        v
    };
    let s = |v: &mut View, f: &dyn Fn(&mut Status)| f(v.status.as_mut().unwrap());
    let speaker = |name: &str| Endpoint {
        id: name.into(),
        name: name.into(),
        default: false,
        is_virtual: false,
    };
    let long =
        "Micrófono en matriz con cancelación de eco (Intel® Smart Sound para micrófonos digitales)";
    let views: Vec<(&str, View)> = vec![
        ("active", make(S::Processing, &live)),
        ("off", make(S::Stopped, &none)),
        (
            "listening",
            edit(S::Processing, &|v| {
                s(v, &|s| s.listening = true);
                v.trace.clone_from(&live);
            }),
        ),
        ("original", make(S::Bypass, &same)),
        ("muted", make(S::Muted, &muted)),
        ("loading", View::default()),
        (
            "no-engine",
            View {
                error: Some("voicegg-engine.exe: not found".into()),
                ..Default::default()
            },
        ),
        (
            "reconnecting",
            edit(S::Reconnecting, &|v| {
                s(v, &|s| {
                    s.last_error = Some("The microphone stopped sending audio".into());
                })
            }),
        ),
        (
            "no-model",
            edit(S::ModelUnavailable, &|v| {
                s(v, &|s| {
                    s.model = None;
                })
            }),
        ),
        ("ai-error", edit(S::InferenceError, &|_| {})),
        (
            "denied",
            edit(S::DeviceError, &|v| {
                s(v, &|s| {
                    s.last_error = Some("Access is denied. (0x80070005)".into());
                })
            }),
        ),
        ("no-cable", edit(S::Stopped, &|v| s(v, &|s| s.cable = None))),
        (
            "speaker",
            edit(S::Processing, &|v| {
                s(v, &|s| s.cable_is_speaker = true);
                v.trace.clone_from(&live);
                v.outputs = vec![
                    speaker("Auriculares (USB Microphone)"),
                    speaker("Altavoces (Realtek Audio)"),
                ];
            }),
        ),
        (
            "shared",
            edit(S::Processing, &|v| {
                s(v, &|s| s.cable_shared = true);
                v.trace.clone_from(&live);
            }),
        ),
        (
            "long-names",
            edit(S::Processing, &|v| {
                s(v, &|s| {
                    s.microphone = Some(long.into());
                    s.virtual_microphone = Some(format!("CABLE Output ({long})"));
                });
                v.trace.clone_from(&live);
            }),
        ),
    ];
    let shot = |h: &mut Window, name: &str| {
        h.render()
            .unwrap()
            .save(dir.join(format!("{name}.png")))
            .unwrap();
    };
    let standard = WINDOW;
    for (name, v) in &views {
        for (theme, spanish) in [("dark", true), ("light", false)] {
            let mut v = v.clone();
            if let Some(s) = &mut v.status {
                s.settings.theme = theme.into();
            }
            let lang = if spanish { "es" } else { "en" };
            let (mut h, _rx) = window(v.clone(), spanish, standard, 1.0);
            if v.status.is_none() {
                h.ctx.set_theme(if theme == "dark" {
                    egui::Theme::Dark
                } else {
                    egui::Theme::Light
                });
                h.run_steps(2);
            }
            shot(&mut h, &format!("{name}-{theme}-{lang}"));
            if *name == "active" {
                let mut busy = v.clone();
                let b = busy.status.as_mut().unwrap();
                b.listening = true;
                b.settings.sound = Sound {
                    low_cut: true,
                    compressor: 2,
                    body: 2,
                    clarity: -3,
                    volume: 10,
                    ..Default::default()
                };
                let (mut b, _rx) = window(busy, spanish, standard, 1.0);
                shot(&mut b, &format!("busy-{theme}-{lang}"));
                b.state_mut().page = Page::Sound;
                b.run_steps(3);
                shot(&mut b, &format!("sound-on-{theme}-{lang}"));
                h.state_mut().page = Page::Settings;
                h.run_steps(3);
                shot(&mut h, &format!("settings-{theme}-{lang}"));
                h.state_mut().page = Page::Sound;
                h.run_steps(3);
                shot(&mut h, &format!("sound-{theme}-{lang}"));
                h.state_mut().page = Page::Settings;
                for (tab, name) in [(Tab::Audio, "audio"), (Tab::About, "about")] {
                    h.state_mut().tab = tab;
                    h.run_steps(3);
                    shot(&mut h, &format!("settings-{name}-{theme}-{lang}"));
                }
                h.state_mut().tab = Tab::General;
                let mut clipped = v.clone();
                clipped.status.as_mut().unwrap().clipped = true;
                let (mut m, _rx) = window(clipped, spanish, standard, 1.0);
                let menu = if spanish { "Modelo: " } else { "Model: " };
                m.get_by_label_contains(menu).click();
                m.run_steps(20);
                shot(&mut m, &format!("models-{theme}-{lang}"));
                h.state_mut().repository = Some("a/b");
                h.state_mut().updates = crate::updates::Updates::pretend("v9.0.0");
                h.run_steps(3);
                shot(&mut h, &format!("updates-{theme}-{lang}"));
                h.state_mut().repository = None;
                h.state_mut().page = Page::Home;
                h.run_steps(3);
                for _ in 0..3 {
                    h.key_press_modifiers(Modifiers::NONE, Key::Tab);
                    h.run_steps(2);
                }
                shot(&mut h, &format!("focus-{theme}-{lang}"));
                h.get_by_label_contains(if spanish {
                    "Micrófono: "
                } else {
                    "Microphone: "
                })
                .click();
                h.run_steps(20);
                shot(&mut h, &format!("menu-{theme}-{lang}"));
            }
        }
    }
    for scale in [1.25, 1.5, 2.0] {
        let (mut h, _rx) = window(views[0].1.clone(), true, standard, scale);
        shot(&mut h, &format!("scale-{:.0}", scale * 100.0));
    }
    let (mut h, _rx) = window(views[12].1.clone(), true, vec2(356.0, 436.0), 1.0);
    shot(&mut h, "smallest");
}
