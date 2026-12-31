//! Reads the Sonar model from a file the user already has, on their own PC. The file is only read as
//! data, never run, and VoiceGG never ships it.
use ort::session::{Session, SessionInputValue};
use ort::value::TensorRef;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex, num_complex::Complex32};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use voicegg_core::model::{ModelError, ModelInfo, NoiseModel};

const FFT: usize = 1024;
const HOP: usize = 512;
const BINS: usize = FFT / 2 + 1;

struct State {
    input: String,
    output: String,
    shape: Vec<i64>,
    data: Vec<f32>,
}

pub struct PersonalModel {
    info: ModelInfo,
    session: Session,
    states: Vec<State>,
    window: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    history: Vec<f32>,
    frame: Vec<f32>,
    spectrum: Vec<Complex32>,
    interleaved: Vec<f32>,
    tail: Vec<f32>,
}

fn err(e: impl std::fmt::Display) -> ModelError {
    ModelError(e.to_string())
}

fn varint(d: &[u8], p: &mut usize) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let b = *d.get(*p)?;
        *p += 1;
        value |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(value);
        }
    }
    None
}

/// Finds the ONNX message by its header, then walks its top-level fields to find the end.
fn locate(d: &[u8]) -> Option<&[u8]> {
    const HEADER: &[u8] = b"\x08\x08\x12\x07pytorch";
    let start = d.windows(HEADER.len()).position(|w| w == HEADER)?;
    let mut end = start;
    loop {
        let mut p = end;
        let Some(tag) = varint(d, &mut p) else { break };
        if !matches!(tag >> 3, 1..=8 | 14 | 20 | 25) || !matches!(tag & 7, 0 | 2) {
            break;
        }
        let Some(n) = varint(d, &mut p) else { break };
        if tag & 7 == 2 {
            match p.checked_add(n as usize) {
                Some(q) if q <= d.len() => p = q,
                _ => break,
            }
        }
        end = p;
    }
    Some(&d[start..end])
}

/// The file inside an installed SteelSeries GG, if there is one on this PC.
pub fn find_installed() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramW6432"].iter().find_map(|v| {
        let sonar = PathBuf::from(std::env::var_os(v)?).join(r"SteelSeries\GG\apps\sonar");
        let usual = sonar.join(r"driver\apoDriverPackage\Sonar.APO.dll");
        if usual.is_file() {
            Some(usual)
        } else {
            search(&sonar, 4)
        }
    })
}

/// Other versions may keep it in another folder.
fn search(dir: &Path, depth: u32) -> Option<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    let found = entries.iter().find(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Sonar.APO.dll"))
            && p.is_file()
    });
    found.cloned().or_else(|| {
        let deeper = entries.iter().filter(|p| depth > 0 && p.is_dir());
        deeper.into_iter().find_map(|p| search(p, depth - 1))
    })
}

impl PersonalModel {
    pub fn load(dll: &Path) -> Result<Self, ModelError> {
        let bytes = std::fs::read(dll).map_err(|e| err(format!("{}: {e}", dll.display())))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ModelError> {
        let model = locate(bytes).ok_or_else(|| err("No compatible model in this DLL"))?;
        let session = open_models::session(model)?;
        let (rate, overlap, loops) = {
            let meta = session.metadata().map_err(err)?;
            let get = |k: &str| {
                meta.custom(k)
                    .ok_or_else(|| err(format!("Missing metadata {k}")))
            };
            (
                get("SampleRate")?,
                get("OverlapInSamples")?,
                get("DataLoops")?,
            )
        };
        if rate != "48000" || overlap != HOP.to_string() {
            return Err(err("This model version uses another audio format"));
        }
        let mut pairs: Vec<(String, String)> = serde_json::from_str(&loops).map_err(err)?;
        if !pairs.iter().any(|p| p.0 == "in_gru_hidden_state") {
            pairs.push(("in_gru_hidden_state".into(), "out_gru_hidden_state".into()));
        }
        let mut states = Vec::new();
        for (input, output) in pairs {
            let outlet = session.inputs().iter().find(|i| i.name() == input);
            let shape = outlet
                .and_then(|i| i.dtype().tensor_shape())
                .ok_or_else(|| err(format!("Missing input {input}")))?;
            let shape: Vec<i64> = shape.iter().map(|&d| d.max(1)).collect(); // dynamic = 1 channel
            let data = vec![0.0; shape.iter().product::<i64>() as usize];
            states.push(State {
                input,
                output,
                shape,
                data,
            });
        }
        let mut fft = RealFftPlanner::new();
        let mut this = Self {
            info: ModelInfo {
                name: "Sonar".into(),
                hop: HOP,
                latency: HOP,
                test_only: false,
                steady_level: false,
            },
            session,
            states,
            // Square-root Hann twice: perfect reconstruction at 50 % overlap.
            window: (0..FFT)
                .map(|i| (std::f32::consts::PI * i as f32 / FFT as f32).sin())
                .collect(),
            forward: fft.plan_fft_forward(FFT),
            inverse: fft.plan_fft_inverse(FFT),
            history: vec![0.0; HOP],
            frame: vec![0.0; FFT],
            spectrum: vec![Complex32::default(); BINS],
            interleaved: vec![0.0; BINS * 2],
            tail: vec![0.0; HOP],
        };
        // The first inference is slow; do it before real audio arrives.
        this.process(&[0.0; HOP], &mut [0.0; HOP])?;
        this.reset();
        Ok(this)
    }
}

impl NoiseModel for PersonalModel {
    fn info(&self) -> &ModelInfo {
        &self.info
    }

    fn process(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), ModelError> {
        self.frame[..HOP].copy_from_slice(&self.history);
        self.frame[HOP..].copy_from_slice(input);
        self.history.copy_from_slice(input);
        for (x, w) in self.frame.iter_mut().zip(&self.window) {
            *x *= w;
        }
        self.forward
            .process(&mut self.frame, &mut self.spectrum)
            .map_err(err)?;
        for (pair, c) in self
            .interleaved
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(&self.spectrum)
        {
            pair.copy_from_slice(&[c.re, c.im]);
        }
        {
            let mut inputs: Vec<(&str, SessionInputValue)> =
                Vec::with_capacity(self.states.len() + 1);
            let shape = vec![1i64, 1, BINS as i64, 2];
            let x =
                TensorRef::from_array_view((shape, self.interleaved.as_slice())).map_err(err)?;
            inputs.push(("input", x.into()));
            for s in &self.states {
                let t = TensorRef::from_array_view((s.shape.clone(), s.data.as_slice()))
                    .map_err(err)?;
                inputs.push((&s.input, t.into()));
            }
            let results = self.session.run(inputs).map_err(err)?;
            let (_, y) = results["output"].try_extract_tensor::<f32>().map_err(err)?;
            if y.len() != BINS * 2 {
                return Err(err("Unexpected model output"));
            }
            for (c, pair) in self.spectrum.iter_mut().zip(y.as_chunks::<2>().0.iter()) {
                *c = Complex32::new(pair[0], pair[1]);
            }
            for s in &mut self.states {
                let (_, v) = results[s.output.as_str()]
                    .try_extract_tensor::<f32>()
                    .map_err(err)?;
                if v.len() != s.data.len() {
                    return Err(err("Unexpected state size"));
                }
                s.data.copy_from_slice(v);
            }
        }
        // A real signal has no imaginary part at DC and Nyquist.
        self.spectrum[0].im = 0.0;
        self.spectrum[BINS - 1].im = 0.0;
        self.inverse
            .process(&mut self.spectrum, &mut self.frame)
            .map_err(err)?;
        for i in 0..FFT {
            self.frame[i] *= self.window[i] / FFT as f32;
        }
        for (o, (t, f)) in output.iter_mut().zip(self.tail.iter().zip(&self.frame)) {
            *o = t + f;
        }
        self.tail.copy_from_slice(&self.frame[HOP..]);
        Ok(())
    }

    fn reset(&mut self) {
        self.history.fill(0.0);
        self.tail.fill(0.0);
        for s in &mut self.states {
            s.data.fill(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_files_are_refused() {
        assert!(PersonalModel::from_bytes(b"MZ not a model").is_err());
        assert!(PersonalModel::from_bytes(b"\x08\x08\x12\x07pytorch\x1a\x7f").is_err());
    }

    /// Only runs its body where SteelSeries GG is installed.
    #[test]
    fn a_second_model_replaces_the_first() {
        let Some(dll) = find_installed() else { return };
        let _broken = PersonalModel::from_bytes(b"\x08\x08\x12\x07pytorch");
        let mut first = PersonalModel::load(&dll).unwrap();
        let mut second = PersonalModel::load(&dll).unwrap();
        let (mut a, mut b) = ([0.0; HOP], [0.0; HOP]);
        for k in 0..20 {
            let x: [f32; HOP] = std::array::from_fn(|i| ((k * HOP + i) as f32 * 0.05).sin() * 0.3);
            first.process(&x, &mut a).unwrap();
            second.process(&x, &mut b).unwrap();
        }
        assert_eq!(a, b);
    }
}
