//! "Hear myself": plays, on the Windows output, exactly what is being sent to other people.
//! Off by default, never remembered, and it stops by itself when no window is there to stop it.
use crate::engine::Shared;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use voicegg_core::drift::DriftBuffer;
use voicegg_windows::render::{self, Mode};
use voicegg_windows::{Com, Error, Result, devices};

/// 25 ms: as little as absorbs the block sizes of both devices.
const CUSHION: usize = 1_200;
/// 10 ms to fade in and out.
const FADE: f32 = 1.0 / 480.0;

#[derive(Default)]
pub struct Monitor {
    pub on: AtomicBool,
    pub failed: AtomicBool,
    /// 0..=100.
    volume: AtomicU8,
    output: Mutex<Option<String>>,
    /// The user chose other headphones while listening.
    moved: AtomicBool,
}

impl Monitor {
    pub fn set(&self, output: Option<&str>, volume: u8) {
        self.volume.store(volume.clamp(10, 100), Relaxed);
        let mut now = self.output.lock().unwrap_or_else(|e| e.into_inner());
        if now.as_deref() != output {
            *now = output.map(Into::into);
            self.moved.store(true, Relaxed);
        }
    }
}

/// Glides towards `target`. True while there is still something to hear.
fn fade(out: &mut [f32], gain: &mut f32, target: f32) -> bool {
    for x in out {
        *gain += (target - *gain).clamp(-FADE, FADE);
        *x *= *gain;
    }
    target > 0.0 || *gain > 0.0
}

fn play(sh: &Shared, rx: &mut rtrb::Consumer<f32>) -> Result<()> {
    let _com = Com::new()?;
    sh.monitor.moved.store(false, Relaxed);
    let chosen = sh.monitor.output.lock();
    let chosen = chosen.unwrap_or_else(|e| e.into_inner()).clone();
    // Chosen headphones that are not there are an error: never somewhere else by surprise.
    let id = match chosen {
        Some(id) => id,
        None => devices::default_output()?,
    };
    if devices::is_cable(&id) {
        return Err(Error::empty()); // it would go to other people, twice
    }
    while rx.pop().is_ok() {} // nothing from an earlier time
    let mut buffer = DriftBuffer::new(CUSHION);
    let mut gain = 0.0;
    render::run(&id, Mode::Shared, |out| {
        while let Ok(x) = rx.pop() {
            buffer.write(&[x]);
        }
        buffer.read(out);
        let m = &sh.monitor;
        let on = m.on.load(Relaxed) && sh.running() && !m.moved.load(Relaxed);
        let volume = f32::from(m.volume.load(Relaxed)) / 100.0;
        fade(out, &mut gain, if on { volume } else { 0.0 })
    })
}

/// Its own thread, asleep while nobody listens.
pub fn run(sh: &Shared, mut rx: rtrb::Consumer<f32>) {
    while !sh.quitting() {
        if !sh.monitor.on.load(Relaxed) {
            std::thread::park();
            continue;
        }
        if play(sh, &mut rx).is_err() {
            sh.monitor.failed.store(true, Relaxed);
        } else if sh.monitor.moved.load(Relaxed) && sh.running() {
            continue;
        }
        // Turned off, engine stopped, or the headphones went away: always a new decision.
        sh.monitor.on.store(false, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_stops_without_a_click() {
        let mut gain = 0.0;
        let mut all = vec![0.0]; // silence before
        for target in [1.0, 1.0, 0.0, 0.0] {
            let mut block = [0.5; 480];
            let more = fade(&mut block, &mut gain, target);
            all.extend(block);
            assert_eq!(more, all.last() != Some(&0.0) || target > 0.0);
        }
        assert_eq!(all[900], 0.5);
        assert_eq!(all.last(), Some(&0.0));
        assert!(all.windows(2).all(|w| (w[1] - w[0]).abs() < 0.002));
    }
}
