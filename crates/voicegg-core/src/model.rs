//! Contract between the audio engine and a noise suppression model.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub name: String,
    /// Samples consumed and produced per call.
    pub hop: usize,
    /// Delay between an input sample and the matching output sample, on top of framing.
    pub latency: usize,
    /// True for development stand-ins that do not suppress noise.
    pub test_only: bool,
    /// Loses part of a quiet voice, so it is always given one at a steady level.
    pub steady_level: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelError(pub String);

/// A mono 48 kHz model. `process` runs on the audio thread: it must not allocate or block.
/// AVX2, FMA and F16C: 2013 or later, but missing in many cheap laptops. Without them the included
/// models run on ONNX Runtime, and only the lightest one is sure to keep up.
pub fn fast_processor() -> bool {
    #[cfg(target_arch = "x86_64")]
    return is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c");
    #[cfg(not(target_arch = "x86_64"))]
    false
}

pub trait NoiseModel: Send {
    fn info(&self) -> &ModelInfo;
    fn process(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), ModelError>;
    fn reset(&mut self);
}

/// Pure delay. Exercises framing and alignment; it does NOT remove noise.
pub struct TestDelay {
    info: ModelInfo,
    line: Vec<f32>,
    pos: usize,
}

impl TestDelay {
    pub fn new(hop: usize, latency: usize) -> Self {
        Self {
            info: ModelInfo {
                name: "TEST ONLY: delay, no noise suppression".into(),
                hop,
                latency,
                test_only: true,
                steady_level: false,
            },
            line: vec![0.0; latency.max(1)],
            pos: 0,
        }
    }
}

impl NoiseModel for TestDelay {
    fn info(&self) -> &ModelInfo {
        &self.info
    }
    fn process(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), ModelError> {
        if self.info.latency == 0 {
            output.copy_from_slice(input);
            return Ok(());
        }
        for (i, o) in input.iter().zip(output) {
            *o = std::mem::replace(&mut self.line[self.pos], *i);
            self.pos = (self.pos + 1) % self.line.len();
        }
        Ok(())
    }
    fn reset(&mut self) {
        self.line.fill(0.0);
        self.pos = 0;
    }
}
