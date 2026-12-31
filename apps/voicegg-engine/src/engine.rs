//! Audio thread, its supervisor, and the lock-free values they share with the control side.
use crate::monitor::{self, Monitor};
use open_models::{FastEnhancer, Voice};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use voicegg_core::config::Settings;
use voicegg_core::drift::DriftBuffer;
use voicegg_core::model::NoiseModel;
use voicegg_core::pipeline::Pipeline;
use voicegg_core::protocol::Timing;
use voicegg_core::relay::Relay;
use voicegg_core::sound::Sound;
use voicegg_core::state::{Device, EngineState, Facts, Model};
use voicegg_core::timing::Histogram;
use voicegg_windows::capture::{self, End, Event};
use voicegg_windows::render::{self, Mode};
use voicegg_windows::{Com, devices};

/// Audio held between microphone and cable: 25 ms absorbs both devices' block sizes.
const CUSHION: usize = 1_200;
/// It may grow this far, 60 ms, on a PC that delivers audio late. Measured: with the PC at
/// full load, the fixed cushion ran dry 19 times a minute.
const CUSHION_MAX: usize = 2_880;
/// One of these is as loud as a microphone can say.
const FULL_SCALE: f32 = 0.99;
const ACCESS_DENIED: i32 = 0x8007_0005_u32 as i32;

const DEVICES: [Device; 6] = [
    Device::Closed,
    Device::Opening,
    Device::Open,
    Device::Streaming,
    Device::Lost,
    Device::Failed,
];
const MODELS: [Model; 3] = [Model::Missing, Model::Loaded, Model::Failed];

/// Touched by the audio thread only while opening a device, never while streaming.
#[derive(Default)]
pub struct Text {
    pub wanted: Option<String>,
    pub microphone: Option<String>,
    /// Name other apps see, while the cable is being fed.
    pub cable: Option<String>,
    /// Refreshed by the control thread every two seconds.
    pub cable_installed: Option<String>,
    pub cable_is_speaker: bool,
    pub cable_shared: bool,
    pub cable_error: Option<String>,
    pub model: Option<String>,
    pub error: Option<String>,
    pub model_error: Option<String>,
    pub cable_is_microphone: bool,
}

/// 100 ns units, as `capture::now`, in one sample and in one millisecond.
const SAMPLE: f64 = 10_000_000.0 / 48_000.0;
const MS: f32 = 10_000.0;

struct Times {
    /// Moment when the voice sent to the cable as sample zero was recorded. With it, the cable
    /// thread knows how old any sample is.
    origin: AtomicI64,
    capture: Histogram,
    work: Histogram,
    cushion: Histogram,
    total: Histogram,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            origin: AtomicI64::new(0),
            capture: Histogram::new(0.25),
            work: Histogram::new(0.05),
            cushion: Histogram::new(0.5),
            total: Histogram::new(0.5),
        }
    }
}

impl Times {
    fn clear(&self) {
        self.origin.store(0, Relaxed);
        for h in [&self.capture, &self.work, &self.cushion, &self.total] {
            h.clear();
        }
    }
}

#[derive(Default)]
pub struct Shared {
    enabled: AtomicBool,
    bypass: AtomicBool,
    pub muted: AtomicBool,
    quit: AtomicBool,
    /// Bumped to make the audio thread reopen the device.
    generation: AtomicU64,
    intensity: AtomicU8,
    /// `Sound::pack`.
    sound: AtomicU64,
    device: AtomicU8,
    model: AtomicU8,
    pub test_only: AtomicBool,
    level_in: AtomicU32,
    level_out: AtomicU32,
    process_ms: AtomicU32,
    model_load: AtomicU32,
    /// Samples left to go on saying that the microphone distorts.
    clipped: AtomicU32,
    /// Samples between a sound entering the model and leaving it.
    model_delay: AtomicU32,
    pub discontinuities: AtomicU64,
    pub dropped: AtomicU64,
    pub output_glitches: AtomicU64,
    pub cushion: AtomicU32,
    text: Mutex<Text>,
    /// A model already loaded, waiting for the audio thread to take it.
    new_model: Mutex<Option<Pipeline>>,
    has_new_model: AtomicBool,
    /// The one it replaced, waiting to be freed away from the audio.
    old_model: Mutex<Option<Pipeline>>,
    times: Times,
    pub monitor: Monitor,
}

impl Shared {
    pub fn text(&self) -> MutexGuard<'_, Text> {
        self.text.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn running(&self) -> bool {
        self.enabled.load(Relaxed) && !self.quitting()
    }
    pub fn quitting(&self) -> bool {
        self.quit.load(Relaxed)
    }
    fn facts(&self) -> Facts {
        Facts {
            enabled: self.enabled.load(Relaxed),
            muted: self.muted.load(Relaxed),
            bypass: self.bypass.load(Relaxed),
            device: DEVICES[self.device.load(Relaxed) as usize],
            model: MODELS[self.model.load(Relaxed) as usize],
        }
    }
    pub fn state(&self) -> EngineState {
        self.facts().state()
    }
    fn set_device(&self, d: Device) {
        self.device.store(d as u8, Relaxed);
        if d != Device::Streaming {
            for level in [
                &self.level_in,
                &self.level_out,
                &self.process_ms,
                &self.model_load,
                &self.clipped,
            ] {
                level.store(0, Relaxed);
            }
        }
    }
    /// Part of the whole processor used by the model, in percent, as the Task Manager counts it.
    pub fn model_cpu(&self) -> f32 {
        let cores = thread::available_parallelism().map_or(1, |n| n.get());
        f32::from_bits(self.model_load.load(Relaxed)) * 100.0 / cores as f32
    }
    pub fn clipped(&self) -> bool {
        self.clipped.load(Relaxed) > 0
    }
    pub fn delay_ms(&self) -> u32 {
        self.times.total.spread().p50.round() as u32
    }
    pub fn timing(&self) -> Timing {
        Timing {
            capture: self.times.capture.spread(),
            work: self.times.work.spread(),
            cushion: self.times.cushion.spread(),
            total: self.times.total.spread(),
            model: self.model_delay.load(Relaxed) as f32 / 48.0,
        }
    }
    pub fn levels(&self) -> (f32, f32, f32) {
        let get = |a: &AtomicU32| f32::from_bits(a.load(Relaxed));
        (
            get(&self.level_in),
            get(&self.level_out),
            get(&self.process_ms),
        )
    }
}

pub struct Engine {
    pub shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    output: Option<JoinHandle<()>>,
    monitor: Option<JoinHandle<()>>,
}

/// Where the audio thread sends the finished voice.
struct Outputs {
    cable: rtrb::Producer<f32>,
    monitor: rtrb::Producer<f32>,
}

impl Engine {
    pub fn start(settings: &Settings) -> Self {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let mut engine = Self {
            shared,
            thread: None,
            output: None,
            monitor: None,
        };
        engine.apply(settings);
        let (cable, rx) = rtrb::RingBuffer::new(9_600);
        let (monitor, heard) = rtrb::RingBuffer::new(9_600);
        let tx = Outputs { cable, monitor };
        let cleaner = settings.cleaner.clone();
        let m = s.clone();
        engine.monitor = Some(thread::spawn(move || monitor::run(&m, heard)));
        let o = s.clone();
        engine.output = Some(thread::spawn(move || feed_cable(&o, rx)));
        engine.thread = Some(thread::spawn(move || supervise(&s, tx, &cleaner)));
        engine
    }

    /// Intensity, bypass and mute take effect on the next hop; only a new device reopens capture.
    pub fn apply(&self, s: &Settings) {
        let sh = &self.shared;
        sh.intensity.store(s.intensity.min(100), Relaxed);
        sh.bypass.store(s.bypass(), Relaxed);
        sh.sound.store(s.sound.limited().pack(), Relaxed);
        sh.muted.store(s.muted, Relaxed);
        sh.monitor
            .set(s.monitor_output.as_deref(), s.monitor_volume);
        let changed = {
            let mut t = sh.text();
            let changed = t.wanted != s.microphone;
            t.wanted.clone_from(&s.microphone);
            changed
        };
        if sh.enabled.swap(s.enabled, Relaxed) != s.enabled || changed {
            self.reopen();
        }
    }

    /// Changes the model without reopening anything: the audio thread blends one into the other.
    pub fn use_model(&self, m: Box<dyn NoiseModel>) {
        self.tidy();
        let next = Some(Pipeline::new(Some(m)));
        let waiting = &self.shared.new_model;
        // One that never got to run is freed here.
        let _unused = std::mem::replace(
            &mut *waiting.lock().unwrap_or_else(|e| e.into_inner()),
            next,
        );
        self.shared.has_new_model.store(true, Relaxed);
        if let Some(t) = &self.thread {
            t.thread().unpark(); // it may be asleep, with no audio coming
        }
    }

    /// Frees the model that was replaced. Called now and then by the control thread.
    pub fn tidy(&self) {
        let old = self.shared.old_model.try_lock().ok();
        drop(old.and_then(|mut o| o.take()));
    }

    /// Hear yourself, or stop.
    pub fn listen(&self, on: bool) {
        self.shared.monitor.failed.store(false, Relaxed);
        self.shared
            .monitor
            .on
            .store(on && self.shared.running(), Relaxed);
        if let Some(t) = &self.monitor {
            t.thread().unpark();
        }
    }

    pub fn reopen(&self) {
        self.shared.generation.fetch_add(1, Relaxed);
        for t in [&self.thread, &self.output, &self.monitor]
            .into_iter()
            .flatten()
        {
            t.thread().unpark();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.quit.store(true, Relaxed);
        self.reopen();
        for t in [self.thread.take(), self.output.take(), self.monitor.take()]
            .into_iter()
            .flatten()
        {
            let _ = t.join();
        }
    }
}

/// Test runs set VOICEGG_INSTANCE to get their own settings, model and pipe.
pub fn instance() -> String {
    std::env::var("VOICEGG_INSTANCE").map_or(String::new(), |s| format!("-{s}"))
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join(format!("VoiceGG{}", instance()))
}

pub fn imported_model() -> PathBuf {
    data_dir().join("model.dll")
}

/// The model with that name in `CLEANERS`.
pub fn load_model(cleaner: &str) -> Result<Box<dyn NoiseModel>, String> {
    let voice = match cleaner {
        "fast-m" => Voice::Medium,
        "medium-v9" => Voice::Medium9,
        "tono-9" => Voice::Tono,
        "fast-s" => Voice::Small,
        _ => return load_sonar(),
    };
    match FastEnhancer::new(voice) {
        Ok(m) => Ok(Box::new(m)),
        Err(e) => Err(format!("AI model: {}", e.0)),
    }
}

/// The file the user imported, or the one VOICEGG_MODEL points to.
fn load_sonar() -> Result<Box<dyn NoiseModel>, String> {
    #[cfg(feature = "test-provider")]
    return Ok(Box::new(voicegg_core::model::TestDelay::new(512, 512)));
    #[cfg(not(feature = "test-provider"))]
    {
        let path = std::env::var_os("VOICEGG_MODEL").map_or_else(imported_model, PathBuf::from);
        match personal_model::PersonalModel::load(&path) {
            Ok(m) => Ok(Box::new(m)),
            Err(e) => Err(format!("AI model: {}", e.0)),
        }
    }
}

/// Plays the processed voice into the cable while the engine is on. Silence when nothing comes.
fn feed_cable(sh: &Shared, mut rx: rtrb::Consumer<f32>) {
    let Ok(_com) = Com::new() else { return };
    let mut refused = 0;
    let mut taken = 0u64;
    while !sh.quit.load(Relaxed) {
        if sh.enabled.load(Relaxed)
            && let Ok(Some(cable)) = devices::cable()
        {
            // Exclusive keeps the voice out of screen sharing. Shared is the last resort, after
            // several refusals, and the window says so.
            let mode = if refused < 4 {
                Mode::Exclusive
            } else {
                Mode::Shared
            };
            let mut buffer = DriftBuffer::new(CUSHION).adaptive(CUSHION_MAX);
            while rx.pop().is_ok() {
                taken += 1;
            } // never send audio from an earlier session
            let mut open = false;
            let result = render::run(&cable.playback, mode, |out| {
                if !open {
                    open = true;
                    let mut t = sh.text();
                    t.cable = Some(cable.name.clone());
                    t.cable_shared = mode == Mode::Shared;
                    t.cable_error = None;
                }
                while let Ok(x) = rx.pop() {
                    buffer.write(&[x]);
                    taken += 1;
                }
                let origin = sh.times.origin.load(Relaxed);
                if origin != 0 && buffer.running() {
                    let held = buffer.fill();
                    let recorded = origin as f64 + (taken as f64 - held) * SAMPLE;
                    let age = (capture::now() as f64 - recorded) as f32 / MS;
                    sh.times.total.add(age);
                    sh.times.cushion.add(held as f32 / 48.0);
                }
                buffer.read(out);
                sh.output_glitches
                    .store(buffer.underruns + buffer.overruns, Relaxed);
                sh.cushion.store(buffer.target() as u32, Relaxed);
                sh.enabled.load(Relaxed) && !sh.quit.load(Relaxed)
            });
            refused = if open { 0 } else { refused + 1 };
            let mut t = sh.text();
            t.cable = None;
            t.cable_shared = false;
            t.cable_error = result
                .err()
                .map(|e| format!("Virtual microphone: {} ({:#010x})", e.message(), e.code().0));
        }
        if !sh.quit.load(Relaxed) {
            thread::park_timeout(Duration::from_millis(500));
        }
    }
}

/// The audio thread never waits for these locks: if one is taken, it tries at the next block.
fn change_model(sh: &Shared, relay: &mut Relay) {
    if let Ok(mut old) = sh.old_model.try_lock()
        && old.is_none()
    {
        *old = relay.take_left();
    }
    if !relay.busy()
        && sh.has_new_model.load(Relaxed)
        && let Ok(mut new) = sh.new_model.try_lock()
    {
        sh.has_new_model.store(false, Relaxed);
        if let Some(next) = new.take() {
            announce(sh, &next);
            relay.change(next);
        }
    }
}

fn announce(sh: &Shared, pipe: &Pipeline) {
    if let Some(m) = pipe.model() {
        sh.model.store(Model::Loaded as u8, Relaxed);
        sh.test_only.store(m.info().test_only, Relaxed);
        let delay = m.info().hop + m.info().latency;
        sh.model_delay.store(delay as u32, Relaxed);
        let mut t = sh.text();
        t.model = Some(m.info().name.clone());
        t.model_error = None;
    }
}

fn supervise(sh: &Shared, mut tx: Outputs, cleaner: &str) {
    let _com = match Com::new() {
        Ok(c) => c,
        Err(e) => {
            sh.text().error = Some(e.message());
            return sh.set_device(Device::Failed);
        }
    };
    let model = load_model(cleaner)
        .map_err(|e| sh.text().model_error = Some(e))
        .ok();
    let pipe = Pipeline::new(model);
    announce(sh, &pipe);
    let mut relay = Relay::new(pipe);
    let mut sent = 0u64;
    let mut failures = 0u32;
    while !sh.quit.load(Relaxed) {
        let generation = sh.generation.load(Relaxed);
        // No audio now: whatever is waiting takes over at once.
        change_model(sh, &mut relay);
        relay.reset();
        if !sh.enabled.load(Relaxed) {
            sh.set_device(Device::Closed);
            sh.text().microphone = None;
            failures = 0;
            thread::park_timeout(Duration::from_secs(5));
            continue;
        }
        if failures == 0 {
            sh.set_device(Device::Opening);
        }
        let mut streamed = false;
        let result = session(
            sh,
            &mut relay,
            &mut tx,
            &mut sent,
            generation,
            &mut streamed,
        );
        if sh.generation.load(Relaxed) != generation {
            failures = 0;
            continue; // the user changed something: reopen now
        }
        if streamed {
            failures = 0;
        }
        match result {
            Ok(End::Stopped) => continue, // the default microphone changed
            Ok(End::Stalled) => {
                sh.text().error = Some("The microphone stopped sending audio".into());
                sh.set_device(Device::Lost);
            }
            Err(e) => {
                let denied = e.code().0 == ACCESS_DENIED;
                sh.text().error = Some(format!("{} ({:#010x})", e.message(), e.code().0));
                sh.set_device(if denied { Device::Failed } else { Device::Lost });
            }
        }
        // 0.5 s, 1 s, 2 s, 4 s, then every 8 s.
        let wait = Duration::from_millis(500 << failures.min(4));
        failures += 1;
        let until = Instant::now() + wait;
        while Instant::now() < until && sh.generation.load(Relaxed) == generation {
            thread::park_timeout(until.saturating_duration_since(Instant::now()));
        }
    }
    sh.set_device(Device::Closed);
}

fn session(
    sh: &Shared,
    relay: &mut Relay,
    tx: &mut Outputs,
    sent: &mut u64,
    generation: u64,
    streamed: &mut bool,
) -> voicegg_windows::Result<End> {
    let wanted = sh.text().wanted.clone();
    // An explicit choice is never replaced by another microphone: we wait for it to return.
    let cable = devices::cable()?.map(|c| c.microphone);
    let refuse = |why: &str| {
        Err(voicegg_windows::Error::new(
            voicegg_windows::HRESULT(ACCESS_DENIED),
            why,
        ))
    };
    let id = match wanted {
        Some(id) => id,
        None => {
            // The default is often the cable itself, because that is what other apps should use.
            let id = devices::default_microphone()?;
            let all = devices::microphones()?;
            if Some(&id) == cable.as_ref() || !all.iter().any(|d| d.id == id) {
                match all.into_iter().find(|d| !d.is_virtual) {
                    Some(d) => d.id,
                    None => return refuse("No physical microphone found"),
                }
            } else {
                id
            }
        }
    };
    if Some(&id) == cable.as_ref() {
        // Our own output as input would be an endless loop.
        return refuse("This is VoiceGG's own output. Choose your real microphone");
    }
    relay.reset();
    sh.times.clear();
    if relay.now().model().is_some() {
        sh.model.store(Model::Loaded as u8, Relaxed);
    }
    capture::run(&id, |event| {
        match event {
            Event::Opened { name } => {
                let mut t = sh.text();
                t.microphone = Some(name.to_owned());
                t.error = None;
                drop(t);
                sh.set_device(Device::Open);
            }
            Event::Idle => {}
            Event::Audio {
                samples,
                recorded,
                discontinuity,
            } => {
                if !*streamed {
                    *streamed = true;
                    sh.set_device(Device::Streaming);
                }
                if discontinuity {
                    sh.discontinuities.fetch_add(1, Relaxed);
                }
                change_model(sh, relay);
                block(sh, relay, tx, sent, samples, recorded);
            }
        }
        sh.generation.load(Relaxed) == generation
    })
}

fn block(
    sh: &Shared,
    relay: &mut Relay,
    tx: &mut Outputs,
    sent: &mut u64,
    samples: &[f32],
    recorded: i64,
) {
    let start = Instant::now();
    if recorded > 0 {
        let late = (capture::now() - recorded) as f32 / MS;
        sh.times.capture.add(late);
    }
    let output = sh.facts().state().output();
    let intensity = f32::from(sh.intensity.load(Relaxed)) / 100.0;
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let sound = Sound::unpack(sh.sound.load(Relaxed));
    let mut out = None;
    // Straight to the cable thread, without locks.
    let listening = sh.monitor.on.load(Relaxed);
    relay.push(samples, sound, output, intensity, |hop| {
        out = Some(out.unwrap_or(0.0f32).max(peak(hop)));
        for &x in hop {
            if tx.cable.push(x).is_ok() {
                *sent += 1; // full only when no cable is reading
            }
            if listening {
                let _ = tx.monitor.push(x);
            }
        }
    });
    let pipe = relay.now();
    if let Some(m) = pipe.model()
        && recorded > 0
        && !relay.busy()
    {
        // The last sample sent entered the model this long before the end of this block.
        let behind = pipe.waiting() + m.info().latency;
        let last = recorded as f64 + (samples.len() as f64 - behind as f64) * SAMPLE;
        let origin = last - *sent as f64 * SAMPLE;
        sh.times.origin.store(origin as i64, Relaxed);
    }
    if pipe.model_failed() {
        sh.model.store(Model::Failed as u8, Relaxed);
    }
    let loudest = peak(samples);
    sh.level_in.store(loudest.min(1.0).to_bits(), Relaxed);
    let left = sh.clipped.load(Relaxed);
    let left = if loudest >= FULL_SCALE {
        96_000
    } else {
        left.saturating_sub(samples.len() as u32)
    };
    sh.clipped.store(left, Relaxed);
    if let Some(p) = out {
        sh.level_out.store(p.to_bits(), Relaxed);
    }
    sh.model_load.store(pipe.load().to_bits(), Relaxed);
    sh.dropped.store(pipe.dropped(), Relaxed);
    let ms = start.elapsed().as_secs_f32() * 1000.0;
    sh.times.work.add(ms);
    let old = f32::from_bits(sh.process_ms.load(Relaxed));
    sh.process_ms
        .store((old + (ms - old) * 0.05).to_bits(), Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_and_model_codes_match_their_tables() {
        assert!(DEVICES.iter().enumerate().all(|(i, d)| *d as usize == i));
        assert!(MODELS.iter().enumerate().all(|(i, m)| *m as usize == i));
    }

    #[test]
    fn disabled_engine_opens_nothing_and_stops_cleanly() {
        let e = Engine::start(&Settings::default());
        thread::sleep(Duration::from_millis(100));
        assert_eq!(e.shared.state(), EngineState::Stopped);
        assert!(e.shared.text().microphone.is_none());
        drop(e);
    }

    /// Opens the real Windows output but plays only silence.
    #[test]
    #[ignore = "needs an audio output"]
    fn hearing_myself_keeps_up_and_stops_at_once() {
        let sh = Arc::new(Shared::default());
        sh.enabled.store(true, Relaxed);
        sh.monitor.on.store(true, Relaxed);
        let (mut tx, rx) = rtrb::RingBuffer::new(9_600);
        let s = sh.clone();
        let t = thread::spawn(move || monitor::run(&s, rx));
        let (start, mut sent, mut most) = (Instant::now(), 0usize, 0usize);
        while start.elapsed() < Duration::from_secs(4) {
            while sent < (start.elapsed().as_secs_f64() * 48_000.0) as usize {
                assert!(tx.push(0.0).is_ok(), "nobody is reading");
                sent += 1;
            }
            if start.elapsed() > Duration::from_secs(1) {
                most = most.max(9_600 - tx.slots());
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(sh.monitor.on.load(Relaxed) && !sh.monitor.failed.load(Relaxed));
        println!("waiting at most {:.0} ms", most as f32 / 48.0);
        assert!(most < 2_400, "delay grows: {most}");
        sh.monitor.on.store(false, Relaxed);
        sh.quit.store(true, Relaxed);
        let stop = Instant::now();
        t.thread().unpark();
        t.join().unwrap();
        println!("stopped in {} ms", stop.elapsed().as_millis());
        assert!(stop.elapsed() < Duration::from_millis(300));
    }

    #[test]
    fn hearing_myself_needs_a_running_engine() {
        let e = Engine::start(&Settings::default());
        e.listen(true);
        assert!(!e.shared.monitor.on.load(Relaxed));
        drop(e); // the sleeping thread must wake up and leave
    }

    #[test]
    fn unknown_microphone_reconnects_instead_of_switching() {
        let e = Engine::start(&Settings {
            enabled: true,
            microphone: Some("{0.0.1.00000000}.{00000000-0000-0000-0000-000000000000}".into()),
            ..Default::default()
        });
        for _ in 0..100 {
            if e.shared.state() == EngineState::Reconnecting {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(e.shared.state(), EngineState::Reconnecting);
        assert!(e.shared.text().microphone.is_none());
        assert!(e.shared.text().error.is_some());
    }
}
