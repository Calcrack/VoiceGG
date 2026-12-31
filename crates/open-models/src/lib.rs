//! Noise suppression models with an open licence, included in the program.
use ort::environment::Environment;
use ort::session::{Session, SessionInputValue};
use ort::value::TensorRef;
use std::sync::OnceLock;
use voicegg_core::model::{ModelError, ModelInfo, NoiseModel};

fn err(e: impl std::fmt::Display) -> ModelError {
    ModelError(e.to_string())
}

/// ONNX Runtime allows one environment per process, ever. It is kept alive so that a second model
/// can be loaded later, also after a failed attempt.
fn environment() -> Result<&'static Environment, ModelError> {
    static SHARED: OnceLock<Result<Environment, String>> = OnceLock::new();
    let create = || {
        let e = ort::init().with_name("voicegg").with_telemetry(false);
        e.build().map_err(|e| e.to_string())
    };
    SHARED.get_or_init(create).as_ref().map_err(err)
}

/// Every model must come from here: one thread, no busy waiting, the shared environment.
pub fn session(model: &[u8]) -> Result<Session, ModelError> {
    Session::builder(environment()?)
        .map_err(err)?
        .with_intra_threads(1)
        .map_err(err)?
        .with_intra_op_spinning(false)
        .map_err(err)?
        .commit_from_memory(model)
        .map_err(err)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voice {
    /// FastEnhancer M: keeps the most voice.
    Medium,
    /// The same design, trained by others to imitate a much larger model.
    Medium9,
    /// Also a student of that model: the quietest pauses.
    Tono,
    /// A third of the work of the others, for processors without AVX2.
    Small,
}

/// Block of the M models. The light one takes longer blocks.
const HOP: usize = 320;
const LIGHT_HOP: usize = 512;
const WINDOW: usize = 1024;

/// Sound in, sound out. The transform and its overlap are inside the model.
pub struct FastEnhancer {
    info: ModelInfo,
    runtime: Runtime,
    frame: Vec<f32>,
}

/// Same weights and same result by ear. The first needs AVX2 (2013 or later) and is over twice
/// as fast; the second works on any PC.
enum Runtime {
    Fast(fast::Fast),
    Onnx(Onnx),
}

impl FastEnhancer {
    pub fn new(voice: Voice) -> Result<Self, ModelError> {
        Self::with(voice, true)
    }

    fn with(voice: Voice, fast: bool) -> Result<Self, ModelError> {
        let (name, small, full): (_, Option<&'static [u8]>, &[u8]) = match voice {
            Voice::Medium => (
                "FastEnhancer M",
                Some(include_bytes!("../models/fastenhancer_m.q8")),
                include_bytes!("../models/fastenhancer_m.onnx"),
            ),
            Voice::Medium9 => (
                "Medium v9",
                Some(include_bytes!("../models/medium_v9.q8")),
                include_bytes!("../models/medium_v9.onnx"),
            ),
            Voice::Small => (
                "FastEnhancer S",
                None,
                include_bytes!("../models/fastenhancer_s.onnx"),
            ),
            Voice::Tono => (
                "Tono 9",
                Some(include_bytes!("../models/tono9.q8")),
                include_bytes!("../models/tono9.onnx"),
            ),
        };
        let hop = if voice == Voice::Small {
            LIGHT_HOP
        } else {
            HOP
        };
        let runtime = match small.filter(|_| fast).and_then(fast::Fast::open) {
            Some(m) => Runtime::Fast(m),
            None => Runtime::Onnx(Onnx::new(full)?),
        };
        let mut this = Self {
            info: ModelInfo {
                name: name.into(),
                hop,
                latency: WINDOW - hop,
                test_only: false,
                steady_level: true,
            },
            runtime,
            frame: vec![0.0; hop],
        };
        // The first inferences are slow; do them before real audio arrives.
        for _ in 0..16 {
            this.process(&vec![0.0; hop], &mut vec![0.0; hop])?;
        }
        this.reset();
        Ok(this)
    }
}

impl NoiseModel for FastEnhancer {
    fn info(&self) -> &ModelInfo {
        &self.info
    }

    fn process(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), ModelError> {
        if input.len() != self.info.hop || output.len() != self.info.hop {
            return Err(err("Wrong block size"));
        }
        for (f, x) in self.frame.iter_mut().zip(input) {
            *f = x.clamp(-1.0, 1.0);
        }
        match &mut self.runtime {
            Runtime::Fast(m) => m.run(&self.frame, output),
            Runtime::Onnx(m) => m.run(&self.frame, output)?,
        }
        Ok(())
    }

    fn reset(&mut self) {
        match &mut self.runtime {
            Runtime::Fast(m) => m.reset(),
            Runtime::Onnx(m) => m.states.iter_mut().for_each(|s| s.data.fill(0.0)),
        }
    }
}

/// faster-enhancer.c, in `faster-enhancer/`.
mod fast {
    use super::HOP;
    use std::ffi::c_void;
    use std::ptr::NonNull;
    use std::sync::Mutex;

    #[link(name = "fe", kind = "static")]
    unsafe extern "C" {
        fn vg_open(weights: *const c_void, size: usize) -> *mut c_void;
        fn vg_run(model: *mut c_void, input: *const f32, output: *mut f32);
        fn vg_reset(model: *mut c_void);
        fn vg_close(model: *mut c_void);
    }

    pub struct Fast(NonNull<c_void>);

    // It only points to memory of its own: weights, state and work space. Whoever holds the model
    // uses it, from any thread, without waiting for other models.
    unsafe impl Send for Fast {}

    impl Fast {
        /// `None` if this processor is too old for it.
        pub fn open(weights: &'static [u8]) -> Option<Self> {
            // Tables shared by all models are filled the first time. Audio never comes here.
            static OPENING: Mutex<()> = Mutex::new(());
            let _alone = OPENING.lock().unwrap_or_else(|e| e.into_inner());
            // The C code checks AVX2, FMA and F16C before using them, and reads `weights` in place.
            NonNull::new(unsafe { vg_open(weights.as_ptr().cast(), weights.len()) }).map(Self)
        }

        pub fn run(&mut self, input: &[f32], output: &mut [f32]) {
            assert!(input.len() == HOP && output.len() == HOP);
            unsafe { vg_run(self.0.as_ptr(), input.as_ptr(), output.as_mut_ptr()) }
        }

        pub fn reset(&mut self) {
            unsafe { vg_reset(self.0.as_ptr()) }
        }
    }

    impl Drop for Fast {
        fn drop(&mut self) {
            unsafe { vg_close(self.0.as_ptr()) }
        }
    }
}

struct State {
    input: String,
    output: String,
    shape: Vec<i64>,
    data: Vec<f32>,
}

struct Onnx {
    session: Session,
    states: Vec<State>,
}

impl Onnx {
    fn new(model: &[u8]) -> Result<Self, ModelError> {
        let session = session(model)?;
        let mut states = Vec::new();
        for i in session.inputs() {
            let Some(n) = i.name().strip_prefix("cache_in_") else {
                continue;
            };
            let shape = i.dtype().tensor_shape().ok_or_else(|| err("No shape"))?;
            let shape: Vec<i64> = shape.iter().copied().collect();
            states.push(State {
                input: i.name().to_owned(),
                output: format!("cache_out_{n}"),
                data: vec![0.0; shape.iter().product::<i64>() as usize],
                shape,
            });
        }
        Ok(Self { session, states })
    }

    fn run(&mut self, frame: &[f32], output: &mut [f32]) -> Result<(), ModelError> {
        let mut inputs: Vec<(&str, SessionInputValue)> = Vec::with_capacity(self.states.len() + 1);
        let shape = vec![1i64, frame.len() as i64];
        let x = TensorRef::from_array_view((shape, frame)).map_err(err)?;
        inputs.push(("wav_in", x.into()));
        for s in &self.states {
            let t =
                TensorRef::from_array_view((s.shape.clone(), s.data.as_slice())).map_err(err)?;
            inputs.push((&s.input, t.into()));
        }
        let results = self.session.run(inputs).map_err(err)?;
        let take = |name: &str, to: &mut [f32]| {
            let (_, v) = results[name].try_extract_tensor::<f32>().map_err(err)?;
            if v.len() != to.len() {
                return Err(err("Unexpected model output"));
            }
            to.copy_from_slice(v);
            Ok(())
        };
        take("wav_out", output)?;
        for s in &mut self.states {
            take(&s.output, &mut s.data)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VOICES: [Voice; 4] = [Voice::Medium, Voice::Medium9, Voice::Tono, Voice::Small];

    /// Hum with harmonics that come and go, like a voice, over steady noise.
    fn sound(blocks: usize) -> Vec<f32> {
        let mut seed = 1u32;
        (0..HOP * blocks)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 16) as f32 / 65_536.0 * 0.04 - 0.02;
                let t = i as f64 / 48_000.0;
                let tone = |k: f64| (t * 150.0 * k * std::f64::consts::TAU).sin() / k;
                let hum: f64 = (1..20).map(|k| tone(f64::from(k))).sum();
                hum as f32 * 0.1 * (t * 9.0).sin().max(0.0) as f32 + noise
            })
            .collect()
    }

    fn run(m: &mut FastEnhancer, x: &[f32]) -> Vec<f32> {
        let mut y = vec![0.0; x.len()];
        let hop = m.info().hop;
        for (x, y) in x.chunks_exact(hop).zip(y.chunks_exact_mut(hop)) {
            m.process(x, y).unwrap();
        }
        y
    }

    fn power(x: &[f32]) -> f32 {
        x.iter().map(|v| v * v).sum()
    }

    /// Steady noise nearly disappears, and a reset gives exactly the same result again.
    #[test]
    fn noise_is_removed_and_reset_forgets() {
        let noise: Vec<f32> = sound(200).iter().map(|x| x.clamp(-0.02, 0.02)).collect();
        for (voice, fast) in VOICES.into_iter().flat_map(|v| [(v, true), (v, false)]) {
            let mut m = FastEnhancer::with(voice, fast).unwrap();
            let mut steady = noise.clone();
            let mut seed = 7u32;
            for x in &mut steady {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *x = (seed >> 16) as f32 / 65_536.0 * 0.1 - 0.05;
            }
            let first = run(&mut m, &steady);
            m.reset();
            assert_eq!(first, run(&mut m, &steady));
            let half = steady.len() / 2;
            let left = power(&first[half..]) / power(&steady[half..]);
            assert!(left < 0.01, "{voice:?}: {left} of the noise is left");
        }
    }

    #[test]
    fn both_runtimes_sound_the_same() {
        let x = sound(300);
        for voice in VOICES {
            let mut fast = FastEnhancer::with(voice, true).unwrap();
            if matches!(fast.runtime, Runtime::Onnx(_)) {
                continue; // this one, or this PC, has no other
            }
            let a = run(&mut fast, &x);
            let b = run(&mut FastEnhancer::with(voice, false).unwrap(), &x);
            let gap: Vec<f32> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
            let db = 10.0 * (power(&b) / power(&gap)).log10();
            assert!(db > 15.0, "{voice:?}: only {db} dB apart");
        }
    }

    /// Changing model while speaking: the next one is loaded, used and dropped beside this one.
    #[test]
    fn models_do_not_disturb_each_other() {
        let x = sound(400);
        let alone = run(&mut FastEnhancer::new(Voice::Medium).unwrap(), &x);
        let mut m = FastEnhancer::new(Voice::Medium).unwrap();
        let other = std::thread::spawn(|| {
            for voice in [Voice::Tono, Voice::Medium, Voice::Tono] {
                let mut m = FastEnhancer::new(voice).unwrap();
                run(&mut m, &sound(40));
            }
        });
        let beside = run(&mut m, &x);
        other.join().unwrap();
        assert_eq!(alone, beside);
        assert_eq!(alone[..HOP * 50], {
            m.reset();
            run(&mut m, &x[..HOP * 50])
        });
    }
}
