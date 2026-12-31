//! Background connection to the engine. Starts it if needed; the window never waits for it.
use crate::trace;
use eframe::egui;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use voicegg_core::protocol::{Microphone, Request, Response, Status};
use voicegg_windows::devices::{self, Endpoint};
use voicegg_windows::{Com, dialogs, pipe};

#[derive(Clone, Default)]
pub struct View {
    pub status: Option<Status>,
    pub devices: Vec<Microphone>,
    pub error: Option<String>,
    /// Speakers to offer while Windows is playing into the cable.
    pub outputs: Vec<Endpoint>,
    /// Peaks before and after cleaning, one pair per reading, oldest first.
    pub trace: VecDeque<(f32, f32)>,
    pub import: Import,
}

/// Progress of adding the AI model.
#[derive(Clone, Default, PartialEq)]
pub enum Import {
    #[default]
    Idle,
    Working,
    Done,
    /// A code from the engine; the window has the words.
    Failed(String),
}

/// What the window is showing, and so how often the engine is asked.
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Watch {
    Levels,
    Facts,
    /// Minimised or covered: no repaints at all.
    Nothing,
}

impl View {
    /// Stores a reading. True if the window would look different.
    fn take(&mut self, new: Status, outputs: Vec<Endpoint>, facts: bool) -> bool {
        let open = new.process_ms > 0.0 || new.level_in > 0.0;
        let moving = open || self.trace.iter().any(|t| *t != (0.0, 0.0));
        if moving {
            if self.trace.len() == trace::KEEP {
                self.trace.pop_front();
            }
            self.trace.push_back((new.level_in, new.level_out));
        }
        // Numbers that change on every reading only matter where they are shown.
        let still = |s: &Status| Status {
            level_in: 0.0,
            level_out: 0.0,
            model_cpu: if facts {
                0.0
            } else {
                (s.model_cpu * 10.0).round()
            },
            process_ms: if facts {
                (s.process_ms * 10.0).round()
            } else {
                0.0
            },
            discontinuities: if facts { s.discontinuities } else { 0 },
            output_glitches: if facts { s.output_glitches } else { 0 },
            dropped_samples: if facts { s.dropped_samples } else { 0 },
            ..s.clone()
        };
        let changed = self.status.as_ref().map(still) != Some(still(&new))
            || !self
                .outputs
                .iter()
                .map(|d| &d.id)
                .eq(outputs.iter().map(|d| &d.id));
        self.status = Some(new);
        self.outputs = outputs;
        self.error = None;
        changed || (moving && !facts)
    }
}

pub struct Link {
    view: Arc<Mutex<View>>,
    watch: Arc<AtomicU8>,
    tx: Option<mpsc::Sender<Request>>,
    thread: Option<JoinHandle<()>>,
}

impl Link {
    pub fn start(ctx: egui::Context) -> Self {
        let view = Arc::new(Mutex::new(View::default()));
        let watch = Arc::new(AtomicU8::new(Watch::Levels as u8));
        let (tx, rx) = mpsc::channel();
        let (v, h) = (view.clone(), watch.clone());
        let thread = std::thread::spawn(move || work(&v, &h, &rx, &ctx));
        Self {
            view,
            watch,
            tx: Some(tx),
            thread: Some(thread),
        }
    }
    /// A link without an engine: shows `view` and hands over what the window asks for.
    #[cfg(test)]
    pub fn fixed(view: View) -> (Self, mpsc::Receiver<Request>) {
        let (tx, rx) = mpsc::channel();
        let link = Self {
            view: Arc::new(Mutex::new(view)),
            watch: Arc::new(AtomicU8::new(0)),
            tx: Some(tx),
            thread: None,
        };
        (link, rx)
    }
    pub fn view(&self) -> View {
        self.view.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn watch(&self, w: Watch) {
        self.watch.store(w as u8, Relaxed);
    }
    pub fn send(&self, r: Request) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(r);
        }
    }
    /// Asks for a file without stopping the window, then imports it.
    pub fn choose_model(&self, title: &'static str) {
        if let Some(tx) = self.tx.clone() {
            std::thread::spawn(move || {
                if let Some(file) = dialogs::choose_dll(title) {
                    let file = file.to_string_lossy().into_owned();
                    let _ = tx.send(Request::ImportModel(Some(file)));
                }
            });
        }
    }
    pub fn quit(&mut self) {
        self.send(Request::Quit);
    }
    /// Delivers what is queued, then ends the thread.
    pub fn finish(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Closes an open window and the engine, and waits until the engine is really gone.
pub fn quit_everything() {
    // A test copy must not close the window of the real one.
    if std::env::var_os("VOICEGG_INSTANCE").is_none() {
        voicegg_windows::tray::close("VoiceGG");
    }
    let Ok(mut c) = Connection::open() else {
        return;
    };
    let _ = c.ask(&Request::Quit);
    drop(c);
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until && Connection::open().is_ok() {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(300)); // the process ends just after its pipe
}

struct Connection {
    writer: File,
    reader: BufReader<File>,
}

impl Connection {
    fn open() -> io::Result<Self> {
        let suffix = std::env::var("VOICEGG_INSTANCE").map_or(String::new(), |s| format!("-{s}"));
        let writer = pipe::connect(&pipe::name(&suffix))?;
        Ok(Self {
            reader: BufReader::new(writer.try_clone()?),
            writer,
        })
    }
    fn ask(&mut self, r: &Request) -> io::Result<Response> {
        let mut bytes = serde_json::to_vec(r)?;
        bytes.push(b'\n');
        self.writer.write_all(&bytes)?;
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&line)?)
    }
}

pub fn launch() -> io::Result<()> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe()?.with_file_name("voicegg-engine.exe");
    Command::new(&exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| io::Error::other(format!("{}: {e}", exe.display())))
}

fn work(view: &Mutex<View>, watch: &AtomicU8, rx: &mpsc::Receiver<Request>, ctx: &egui::Context) {
    let set = |edit: &dyn Fn(&mut View)| edit(&mut view.lock().unwrap_or_else(|e| e.into_inner()));
    let _com = Com::new();
    let mut connection: Option<Connection> = None;
    let (mut launched, mut listed): (Option<Instant>, Option<Instant>) = (None, None);
    loop {
        let mut queue: Vec<Request> = Vec::new();
        let mut closing = false;
        let mut changed = false;
        // Wait for a command or for the next reading; slow down when nobody is looking.
        let watch = watch.load(Relaxed);
        let wait = Duration::from_millis(match watch {
            w if w == Watch::Levels as u8 => 50,
            w if w == Watch::Facts as u8 => 250,
            _ => 1_000,
        });
        match rx.recv_timeout(wait) {
            Ok(r) => queue.push(r),
            Err(mpsc::RecvTimeoutError::Disconnected) => closing = true,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        queue.extend(rx.try_iter());
        // While dragging the slider only the latest position matters.
        let last = queue
            .iter()
            .rposition(|r| matches!(r, Request::SetIntensity(_)));
        let mut i = 0;
        queue.retain(|r| {
            i += 1;
            !matches!(r, Request::SetIntensity(_)) || Some(i - 1) == last
        });

        if connection.is_none() && !closing {
            match Connection::open() {
                Ok(c) => connection = Some(c),
                Err(_) if launched.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) => {
                    launched = Some(Instant::now());
                    if let Err(e) = launch() {
                        changed = true;
                        set(&|v| v.error = Some(e.to_string()));
                    }
                }
                Err(_) => {}
            }
        }
        if let Some(c) = &mut connection {
            let result = (|| -> io::Result<bool> {
                for r in &queue {
                    let importing = matches!(r, Request::ImportModel(_));
                    if importing {
                        set(&|v| v.import = Import::Working);
                        ctx.request_repaint();
                    }
                    let answer = c.ask(r)?;
                    if importing {
                        changed = true;
                        let result = match &answer {
                            Response::Error(e) => Import::Failed(e.clone()),
                            _ => Import::Done,
                        };
                        set(&|v| v.import = result.clone());
                    } else if let Response::Error(e) = answer {
                        set(&|v| v.error = Some(e.clone()));
                    }
                    if *r == Request::Quit {
                        return Ok(false);
                    }
                }
                if closing {
                    return Ok(false);
                }
                if listed.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                    listed = Some(Instant::now());
                    if let Response::Devices(d) = c.ask(&Request::Devices)? {
                        let mut v = view.lock().unwrap_or_else(|e| e.into_inner());
                        changed |= v.devices != d;
                        v.devices = d;
                    }
                }
                if let Response::Status(s) = c.ask(&Request::Status)? {
                    // Also offered as headphones in the settings.
                    let outputs = if s.cable_is_speaker || watch == Watch::Facts as u8 {
                        devices::outputs().unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let mut v = view.lock().unwrap_or_else(|e| e.into_inner());
                    changed |= v.take(*s, outputs, watch == Watch::Facts as u8);
                }
                Ok(true)
            })();
            match result {
                Ok(true) => {}
                Ok(false) => return,
                Err(_) => {
                    connection = None;
                    changed = true;
                    set(&|v| v.status = None);
                }
            }
        }
        if closing {
            return;
        }
        if changed && watch != Watch::Nothing as u8 {
            ctx.request_repaint();
        }
    }
}
