//! Turns capture blocks of any size into model hops and applies intensity, bypass and muting.
use crate::level::Level;
use crate::model::NoiseModel;
use crate::sound::{Finish, Sound};
use crate::state::Output;
use std::collections::VecDeque;
use std::time::Instant;

/// 10 ms at 48 kHz: short enough to feel instant, long enough not to click.
const RAMP: f32 = 1.0 / 480.0;
/// Hop used when there is no model (bypass only): 10 ms.
const DEFAULT_HOP: usize = 480;
/// Input kept while waiting for a full hop. More than this means the thread stalled.
const MAX_PENDING: usize = 9_600;

pub struct Pipeline {
    model: Option<Box<dyn NoiseModel>>,
    failed: bool,
    hop: usize,
    pending: VecDeque<f32>,
    dry: Vec<f32>,
    fed: Vec<f32>,
    gains: Vec<f32>,
    level: Level,
    sound: Sound,
    finish: Finish,
    load: f32,
    wet: Vec<f32>,
    out: Vec<f32>,
    /// Delays the original voice so it lines up with the model output.
    align: Vec<f32>,
    align_pos: usize,
    mix: f32,
    gain: f32,
    last: f32,
    dropped: u64,
}

impl Pipeline {
    pub fn new(model: Option<Box<dyn NoiseModel>>) -> Self {
        let (hop, latency) = model
            .as_ref()
            .map_or((DEFAULT_HOP, 0), |m| (m.info().hop, m.info().latency));
        assert!(hop > 0 && hop <= MAX_PENDING, "unsupported model hop");
        Self {
            model,
            failed: false,
            hop,
            pending: VecDeque::with_capacity(MAX_PENDING),
            dry: vec![0.0; hop],
            fed: vec![0.0; hop],
            gains: vec![1.0; hop],
            level: Level::new(latency),
            sound: Sound::default(),
            finish: Finish::default(),
            load: 0.0,
            wet: vec![0.0; hop],
            out: vec![0.0; hop],
            align: vec![0.0; latency],
            align_pos: 0,
            mix: 0.0,
            gain: 0.0,
            last: 0.0,
            dropped: 0,
        }
    }

    pub fn model(&self) -> Option<&dyn NoiseModel> {
        self.model.as_deref()
    }
    pub fn model_failed(&self) -> bool {
        self.failed
    }
    /// Takes effect on the next hop.
    pub fn set_sound(&mut self, sound: Sound) {
        self.sound = sound;
    }
    /// Time spent in the model for each second of voice: 0.1 is a tenth of one core.
    pub fn load(&self) -> f32 {
        self.load
    }
    /// Samples discarded because the engine could not keep up.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Input that does not fill a hop yet.
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }
    /// Starts already knowing how loud this person speaks.
    pub fn follow(&mut self, other: &Self) {
        self.level.follow(&other.level);
    }

    /// Forget all audio. Call after a gap: reconnection, resume from sleep.
    pub fn reset(&mut self) {
        if let Some(m) = &mut self.model {
            m.reset();
        }
        self.level.reset();
        self.finish.reset();
        self.failed = false;
        self.pending.clear();
        self.align.fill(0.0);
        self.align_pos = 0;
        self.gain = 0.0;
        self.last = 0.0;
    }

    /// `intensity` is 0..=1. `sink` receives one hop at a time.
    pub fn push(
        &mut self,
        input: &[f32],
        output: Output,
        intensity: f32,
        mut sink: impl FnMut(&[f32]),
    ) {
        for &x in input {
            if self.pending.len() == MAX_PENDING {
                self.pending.pop_front();
                self.dropped += 1;
            }
            // A broken driver must not poison the model's recurrent state.
            self.pending.push_back(if x.is_finite() { x } else { 0.0 });
            if self.pending.len() >= self.hop {
                self.run_hop(output, intensity);
                sink(&self.out);
            }
        }
    }

    fn run_hop(&mut self, output: Output, intensity: f32) {
        for d in &mut self.dry {
            *d = self.pending.pop_front().unwrap_or(0.0);
        }
        // The model runs even while muted or bypassed so its state is warm on return.
        if let Some(m) = &mut self.model
            && !self.failed
        {
            let previous = self.level.gain;
            let steady = self.level.next(&self.dry);
            let to = if m.info().steady_level || self.sound.quiet_voice {
                steady
            } else {
                1.0
            };
            // Down at once: ramping down let a shout reach the model distorted.
            let from = previous.min(to);
            for i in 0..self.hop {
                let gain = from + (to - from) * (i + 1) as f32 / self.hop as f32;
                self.gains[i] = self.level.swap(gain);
                self.fed[i] = self.dry[i] * gain;
            }
            self.level.gain = to;
            let start = Instant::now();
            let ok = m.process(&self.fed, &mut self.wet).is_ok();
            let seconds = self.hop as f32 / 48_000.0;
            let load = start.elapsed().as_secs_f32() / seconds;
            self.load += (load - self.load) * (seconds / 2.0); // over about two seconds
            for (y, gain) in self.wet.iter_mut().zip(&self.gains) {
                *y /= gain;
            }
            self.failed = !ok || self.wet.iter().any(|x| !x.is_finite());
        }
        let have_wet = self.model.is_some() && !self.failed;
        if output == Output::Silence || (output == Output::Processed && !have_wet) {
            return self.fade_out();
        }
        let target = if output == Output::Processed {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.gain == 0.0 {
            self.mix = target; // nothing audible yet: no need to glide, and no leak of the original
        }
        for i in 0..self.hop {
            let dry = self.aligned(i);
            self.mix += (target - self.mix).clamp(-RAMP, RAMP);
            self.gain = (self.gain + RAMP).min(1.0);
            let wet = if have_wet { self.wet[i] } else { dry };
            self.last = (dry + (wet - dry) * self.mix) * self.gain;
            self.out[i] = self.last;
        }
        let processed = output == Output::Processed;
        self.finish.run(&self.sound, processed, &mut self.out);
        for x in &mut self.out {
            *x = x.clamp(-1.0, 1.0);
        }
        self.last = self.out[self.hop - 1];
    }

    /// Decays from the last sample sent. New audio never gets out, not even during the fade.
    fn fade_out(&mut self) {
        self.gain = 0.0;
        for i in 0..self.hop {
            self.aligned(i);
            self.last *= 0.97;
            if self.last.abs() < 1e-6 {
                self.last = 0.0;
            }
            self.out[i] = self.last.clamp(-1.0, 1.0);
        }
    }

    fn aligned(&mut self, i: usize) -> f32 {
        if self.align.is_empty() {
            return self.dry[i];
        }
        let x = std::mem::replace(&mut self.align[self.align_pos], self.dry[i]);
        self.align_pos = (self.align_pos + 1) % self.align.len();
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ModelError, ModelInfo, TestDelay};

    fn tone(n: usize) -> Vec<f32> {
        (0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()
    }
    fn run(p: &mut Pipeline, x: &[f32], block: usize, o: Output, k: f32) -> Vec<f32> {
        let mut y = Vec::new();
        for b in x.chunks(block) {
            p.push(b, o, k, |h| y.extend_from_slice(h));
        }
        y
    }

    struct Broken {
        info: ModelInfo,
        after: usize,
        nan: bool,
    }
    impl NoiseModel for Broken {
        fn info(&self) -> &ModelInfo {
            &self.info
        }
        fn process(&mut self, i: &[f32], o: &mut [f32]) -> Result<(), ModelError> {
            o.copy_from_slice(i);
            if self.after == 0 {
                if self.nan {
                    o[3] = f32::NAN;
                    return Ok(());
                }
                return Err(ModelError("boom".into()));
            }
            self.after -= 1;
            Ok(())
        }
        fn reset(&mut self) {}
    }

    #[test]
    fn mixing_is_time_aligned_at_every_intensity() {
        let x = tone(48_000);
        for k in [0.0, 0.3, 0.5, 1.0] {
            let mut p = Pipeline::new(Some(Box::new(TestDelay::new(512, 700))));
            let y = run(&mut p, &x, 480, Output::Processed, k);
            for i in 2_000..y.len() {
                assert!((y[i] - x[i - 700]).abs() < 1e-5, "comb filtering at {k}");
            }
        }
    }

    #[test]
    fn output_does_not_depend_on_capture_block_size() {
        let x = tone(20_000);
        let mut reference = None;
        for block in [1, 441, 480, 1_056, 20_000] {
            let mut p = Pipeline::new(Some(Box::new(TestDelay::new(512, 64))));
            let y = run(&mut p, &x, block, Output::Processed, 0.7);
            assert_eq!(p.dropped(), 0);
            assert_eq!(*reference.get_or_insert(y.clone()), y);
        }
    }

    #[test]
    fn model_failure_goes_silent_and_never_leaks_the_microphone() {
        for nan in [false, true] {
            let info = ModelInfo {
                name: "broken".into(),
                hop: 480,
                latency: 0,
                test_only: true,
                steady_level: false,
            };
            let mut p = Pipeline::new(Some(Box::new(Broken {
                info,
                after: 10,
                nan,
            })));
            let y = run(&mut p, &tone(48_000), 480, Output::Processed, 0.5);
            assert!(p.model_failed());
            assert!(y[4_000].abs() > 0.0);
            assert!(y.iter().all(|v| v.is_finite()));
            assert!(y[4_800 + 480..].iter().all(|&v| v == 0.0));
        }
    }

    #[test]
    fn missing_model_is_silent_but_explicit_bypass_works() {
        let x = tone(9_600);
        let mut p = Pipeline::new(None);
        assert!(
            run(&mut p, &x, 480, Output::Processed, 1.0)
                .iter()
                .all(|&v| v == 0.0)
        );
        let y = run(&mut p, &x, 480, Output::Original, 1.0);
        assert_eq!(y[960..], x[960..]);
    }

    #[test]
    fn switching_never_clicks() {
        let x = tone(4_800);
        let mut p = Pipeline::new(Some(Box::new(TestDelay::new(512, 100))));
        let mut y = Vec::new();
        for (o, k) in [
            (Output::Processed, 1.0),
            (Output::Processed, 0.0),
            (Output::Original, 1.0),
            (Output::Silence, 1.0),
            (Output::Processed, 0.4),
        ] {
            y.extend(run(&mut p, &x, 480, o, k));
        }
        // The tone itself moves 0.025 per sample; the input restarts add at most one step each.
        let input_steps = x
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        let restart = (x[0] - x[x.len() - 1]).abs();
        for w in y.windows(2) {
            assert!((w[1] - w[0]).abs() <= input_steps.max(restart) + 0.02);
        }
    }

    /// After a long quiet spell the gain is high, and then somebody shouts.
    #[test]
    fn a_shout_never_reaches_the_model_distorted() {
        struct Loudest(ModelInfo, std::sync::Arc<std::sync::Mutex<f32>>);
        impl NoiseModel for Loudest {
            fn info(&self) -> &ModelInfo {
                &self.0
            }
            fn process(&mut self, i: &[f32], o: &mut [f32]) -> Result<(), ModelError> {
                let mut most = self.1.lock().unwrap();
                *most = i.iter().fold(*most, |a, v| a.max(v.abs()));
                o.copy_from_slice(i);
                Ok(())
            }
            fn reset(&mut self) {}
        }
        let info = ModelInfo {
            name: "loudest".into(),
            hop: 480,
            latency: 0,
            test_only: true,
            steady_level: true,
        };
        let most = std::sync::Arc::new(std::sync::Mutex::new(0.0));
        let mut p = Pipeline::new(Some(Box::new(Loudest(info, most.clone()))));
        let quiet: Vec<f32> = tone(48_000).iter().map(|x| x * 0.01).collect();
        run(&mut p, &quiet, 480, Output::Processed, 1.0);
        let shout: Vec<f32> = tone(4_800).iter().map(|x| x * 1.8).collect();
        let y = run(&mut p, &shout, 480, Output::Processed, 1.0);
        assert!(*most.lock().unwrap() <= 0.96, "{}", most.lock().unwrap());
        assert!(
            y.iter()
                .zip(&shout)
                .skip(480)
                .all(|(y, x)| (y - x).abs() < 1e-3)
        );
    }

    #[test]
    fn invalid_input_is_neutralised() {
        let mut p = Pipeline::new(Some(Box::new(TestDelay::new(480, 0))));
        let y = run(
            &mut p,
            &[f32::NAN, f32::INFINITY].repeat(960),
            480,
            Output::Processed,
            1.0,
        );
        assert!(!p.model_failed());
        assert!(y.iter().all(|&v| v == 0.0));
    }
}
