//! VoiceGG engine. Runs without a window; interfaces connect through a named pipe.
//!
//!   voicegg-engine              run the engine
//!   voicegg-engine ctl <json>   send one request to the running engine and print the answer
mod engine;
mod monitor;
mod tray;

use engine::{Engine, data_dir, imported_model, instance, load_model};
use personal_model::PersonalModel;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use voicegg_core::config::{CLEANERS, LANGUAGES, Settings, THEMES};
use voicegg_core::protocol::{MAX_LINE, Microphone, Request, Response, Status, VERSION};
use voicegg_core::shortcut::Shortcut;
use voicegg_windows::{Com, devices, pipe, startup};

struct App {
    engine: Engine,
    /// When a window last asked: hearing yourself needs one to turn it off.
    seen: Instant,
    settings_requests: u32,
    mute_key_taken: bool,
    settings: Settings,
    path: PathBuf,
}

fn startup_name() -> String {
    format!("VoiceGG{}", instance())
}

/// The window's program starts the engine without a console and leaves.
fn startup_command() -> io::Result<String> {
    let exe = std::env::current_exe()?.with_file_name("VoiceGG.exe");
    Ok(format!("\"{}\" --background", exe.display()))
}

/// Checks the file, keeps a copy next to the settings and starts using it. Errors are codes that
/// the window translates.
fn import_model(app: &Mutex<App>, file: Option<String>) -> Result<(), &'static str> {
    const LARGEST: u64 = 256 << 20;
    let file = match file {
        Some(f) => PathBuf::from(f),
        None => personal_model::find_installed().ok_or("not_installed")?,
    };
    let size = std::fs::metadata(&file).map_err(|_| "unreadable")?.len();
    if size > LARGEST {
        return Err("incompatible");
    }
    let bytes = std::fs::read(&file).map_err(|_| "unreadable")?;
    // Loaded before anything is replaced: a wrong file never breaks a working setup.
    let model = PersonalModel::from_bytes(&bytes).map_err(|_| "incompatible")?;
    let target = imported_model();
    let save = || {
        std::fs::create_dir_all(data_dir())?;
        let tmp = target.with_extension("tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(tmp, &target)
    };
    save().map_err(|_| "not_saved")?;
    let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
    app.engine.use_model(Box::new(model));
    app.change(|s| s.cleaner = "sonar".into());
    Ok(())
}

/// Loaded here, away from the audio: until it is ready, or if it fails, the current one goes on.
fn change_cleaner(app: &Mutex<App>, cleaner: String) -> Response {
    if !CLEANERS.contains(&cleaner.as_str()) {
        return Response::Error(format!("Unknown option: {cleaner}"));
    }
    match load_model(&cleaner) {
        Ok(model) => {
            let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
            app.engine.use_model(model);
            app.change(|s| s.cleaner = cleaner)
        }
        Err(e) => Response::Error(e),
    }
}

/// Windows keeps the name; programs may need a restart to show it.
fn name_cable(app: &Mutex<App>) -> Response {
    match Com::new().and_then(|_com| devices::name_cable()) {
        Ok(name) => {
            let app = app.lock().unwrap_or_else(|e| e.into_inner());
            let mut t = app.engine.shared.text();
            if t.cable.is_some() {
                t.cable = Some(name.clone());
            }
            t.cable_installed = Some(name);
            Response::Ok
        }
        Err(e) => Response::Error(e.message()),
    }
}

impl App {
    fn status(&mut self) -> Status {
        self.seen = Instant::now();
        let s = &self.engine.shared;
        let (level_in, level_out, process_ms) = s.levels();
        let t = s.text();
        Status {
            version: VERSION,
            state: s.state(),
            muted: s.muted.load(Relaxed),
            mute_key_taken: self.mute_key_taken,
            settings: self.settings.clone(),
            microphone: t.microphone.clone(),
            model: t.model.clone(),
            model_test_only: s.test_only.load(Relaxed),
            model_missing: t.model.is_none() && t.model_error.is_some(),
            cable_is_microphone: t.cable_is_microphone,
            listening: s.monitor.on.load(Relaxed),
            listening_failed: s.monitor.failed.load(Relaxed),
            settings_requests: self.settings_requests,
            virtual_microphone: t.cable.clone(),
            cable: t.cable_installed.clone(),
            cable_is_speaker: t.cable_is_speaker,
            cable_shared: t.cable_shared,
            level_in,
            level_out,
            clipped: s.clipped(),
            process_ms,
            model_cpu: s.model_cpu(),
            discontinuities: s.discontinuities.load(Relaxed),
            output_glitches: s.output_glitches.load(Relaxed),
            cushion_ms: s.cushion.load(Relaxed) / 48,
            delay_ms: s.delay_ms(),
            dropped_samples: s.dropped.load(Relaxed),
            last_error: [&t.error, &t.model_error, &t.cable_error]
                .into_iter()
                .flatten()
                .next()
                .cloned(),
        }
    }

    fn timing(&self) -> Response {
        Response::Timing(Box::new(self.engine.shared.timing()))
    }

    fn change(&mut self, edit: impl FnOnce(&mut Settings)) -> Response {
        edit(&mut self.settings);
        self.engine.apply(&self.settings);
        match self.settings.save(&self.path) {
            Ok(()) => Response::Ok,
            Err(e) => Response::Error(format!("Applied, but not saved: {e}")),
        }
    }

    fn handle(&mut self, request: Request) -> Response {
        match request {
            Request::Status => return Response::Status(Box::new(self.status())),
            Request::Timing => return self.timing(),
            Request::SetEnabled(v) => return self.change(|s| s.enabled = v),
            Request::SetSuppression(v) => return self.change(|s| s.suppression = v),
            Request::SetIntensity(v) if v > 100 => {
                return Response::Error("Intensity goes from 0 to 100".into());
            }
            Request::SetSound(v) => {
                return self.change(|s| {
                    s.sound = v.limited();
                    s.keep_my_sound();
                });
            }
            Request::SetIntensity(v) => return self.change(|s| s.intensity = v),
            Request::SetTheme(v) if THEMES.contains(&v.as_str()) => {
                return self.change(|s| s.theme = v);
            }
            Request::SetLanguage(v) if LANGUAGES.contains(&v.as_str()) => {
                return self.change(|s| s.language = v);
            }
            Request::SetTheme(v) | Request::SetLanguage(v) => {
                return Response::Error(format!("Unknown option: {v}"));
            }
            Request::SetMuteKey(v) if !v.is_empty() && Shortcut::parse(&v).is_none() => {
                return Response::Error(format!("Unknown combination: {v}"));
            }
            Request::SetMuteKey(v) => return self.change(|s| s.mute_key = v),
            Request::SetCheckUpdates(on) => return self.change(|s| s.check_updates = on),
            Request::SetMicrophone(id) => return self.change(|s| s.microphone = id),
            Request::SetMuted(v) => return self.change(|s| s.muted = v),
            Request::SetMonitorOutput(id) => return self.change(|s| s.monitor_output = id),
            Request::SetMonitorVolume(v) => {
                return self.change(|s| s.monitor_volume = v.clamp(10, 100));
            }
            Request::RestartEngine => self.engine.reopen(),
            Request::SetListening(on) => {
                self.seen = Instant::now();
                self.engine.listen(on);
            }
            Request::SetStartWithWindows(on) => {
                let done = startup_command().map_err(|e| e.to_string()).and_then(|c| {
                    startup::set(&startup_name(), on.then_some(&c)).map_err(|e| e.message())
                });
                if let Err(e) = done {
                    return Response::Error(e);
                }
                return self.change(|s| s.start_with_windows = on);
            }
            Request::Devices
            | Request::ImportModel(_)
            | Request::SetCleaner(_)
            | Request::NameCable
            | Request::Quit => {} // handled by the connection
        }
        Response::Ok
    }
}

fn list_devices() -> Response {
    let found = Com::new().and_then(|_com| Ok((devices::microphones()?, devices::cable()?)));
    match found {
        Ok((list, cable)) => Response::Devices(
            list.into_iter()
                // Our own output is not a microphone to choose here.
                .filter(|d| cable.as_ref().is_none_or(|c| c.microphone != d.id))
                .map(|d| Microphone {
                    id: d.id,
                    name: d.name,
                    default: d.default,
                    is_virtual: d.is_virtual,
                })
                .collect(),
        ),
        Err(e) => Response::Error(e.message()),
    }
}

fn serve(client: File, app: &Mutex<App>, quit: &std::sync::mpsc::Sender<()>) -> io::Result<()> {
    let mut writer = client.try_clone()?;
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.by_ref().take(MAX_LINE as u64).read_line(&mut line)?;
        if n == 0 || !line.ends_with('\n') {
            return Ok(()); // closed, or longer than any valid request
        }
        let request = serde_json::from_str::<Request>(&line);
        let leaving = matches!(request, Ok(Request::Quit));
        let response = match request {
            Ok(Request::Devices) => list_devices(),
            Ok(Request::NameCable) => name_cable(app),
            Ok(Request::SetCleaner(name)) => change_cleaner(app, name),
            Ok(Request::ImportModel(file)) => match import_model(app, file) {
                Ok(()) => Response::Ok,
                Err(code) => Response::Error(code.into()),
            },
            Ok(r) => app.lock().unwrap_or_else(|e| e.into_inner()).handle(r),
            Err(e) => Response::Error(format!("Invalid request: {e}")),
        };
        let mut bytes = serde_json::to_vec(&response)?;
        bytes.push(b'\n');
        writer.write_all(&bytes)?;
        if leaving {
            let _ = quit.send(());
            return Ok(());
        }
    }
}

fn run() -> io::Result<()> {
    let mut server = pipe::Server::bind(&pipe::name(&instance()))
        .map_err(|e| io::Error::other(format!("VoiceGG is already running ({e})")))?;
    let path = data_dir().join("settings.json");
    let settings = Settings::load(&path);
    // The folder may have moved since start with Windows was turned on.
    if let (Some(old), Ok(new)) = (startup::command(&startup_name()), startup_command())
        && old != new
        && startup::enabled(&startup_name())
    {
        let _ = startup::set(&startup_name(), Some(&new));
    }
    let engine = Engine::start(&settings);
    let app = Arc::new(Mutex::new(App {
        seen: Instant::now(),
        settings_requests: 0,
        mute_key_taken: false,
        engine,
        settings,
        path,
    }));
    let (quit, wait) = std::sync::mpsc::channel();

    let shared = app.clone();
    std::thread::spawn(move || {
        loop {
            match server.accept() {
                Ok(client) => {
                    let (app, quit) = (shared.clone(), quit.clone());
                    std::thread::spawn(move || serve(client, &app, &quit));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    });

    // Main thread: tray icon, plus device checks every two seconds.
    let _com = Com::new().map_err(io::Error::other)?;
    voicegg_windows::tray::run(&mut tray::Tray::new(app.clone(), wait))
        .map_err(io::Error::other)?;
    // Stop capture and release the device before the process ends.
    let mut app = app.lock().unwrap_or_else(|e| e.into_inner());
    let idle = Settings::default();
    drop(std::mem::replace(&mut app.engine, Engine::start(&idle)));
    Ok(())
}

fn ctl(request: &str) -> io::Result<()> {
    let mut p = pipe::connect(&pipe::name(&instance()))?;
    p.write_all(request.trim().as_bytes())?;
    p.write_all(b"\n")?;
    let mut line = String::new();
    BufReader::new(p).read_line(&mut line)?;
    print!("{line}");
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(),
        ["ctl", request] => ctl(request),
        _ => Err(io::Error::other(
            "usage: voicegg-engine [ctl <json request>]",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
