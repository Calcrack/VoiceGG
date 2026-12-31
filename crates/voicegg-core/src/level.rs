//! Models lose part of a quiet voice, so they can get it at a steady level; the original one is
//! given back afterwards.

/// Each output sample is divided by exactly what multiplied it.
pub struct Level {
    loudest: f32,
    pub gain: f32,
    applied: Vec<f32>,
    pos: usize,
}

impl Level {
    const TARGET: f32 = 0.1;
    const MOST: f32 = 30.0;

    /// Taken as very quiet until the voice says otherwise, which it does at once. The other way
    /// round, a quiet microphone lost half of its words during the first seconds.
    const START: f32 = Self::TARGET / Self::MOST;

    pub fn new(latency: usize) -> Self {
        Self {
            loudest: Self::START,
            gain: 1.0,
            applied: vec![1.0; latency],
            pos: 0,
        }
    }

    /// Follows a louder voice at once and a quieter one within seconds.
    pub fn next(&mut self, input: &[f32]) -> f32 {
        let hop = input.len() as f32;
        let rms = (input.iter().map(|x| x * x).sum::<f32>() / hop).sqrt();
        let peak = input.iter().fold(1e-6f32, |a, x| a.max(x.abs()));
        let decay = 1.0 - hop / (48_000.0 * 5.0);
        self.loudest = (self.loudest * decay).max(rms);
        (Self::TARGET / self.loudest.max(1e-6))
            .clamp(1.0, Self::MOST)
            .min((0.95 / peak).max(1.0))
    }

    pub fn follow(&mut self, other: &Self) {
        self.loudest = other.loudest;
    }

    /// Remembers the gain of this sample and returns the one of the sample coming out now.
    pub fn swap(&mut self, gain: f32) -> f32 {
        if self.applied.is_empty() {
            return gain;
        }
        let old = std::mem::replace(&mut self.applied[self.pos], gain);
        self.pos = (self.pos + 1) % self.applied.len();
        old
    }

    pub fn reset(&mut self) {
        self.loudest = Self::START;
        self.gain = 1.0;
        self.applied.fill(1.0);
        self.pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_microphone_is_raised_from_the_first_word() {
        let mut level = Level::new(0);
        let voice = |size: f32| {
            (0..320)
                .map(|i| (i as f32 * 0.05).sin() * size)
                .collect::<Vec<_>>()
        };
        assert!(level.next(&voice(0.01)) > 10.0);
        assert!(
            level.next(&voice(0.5)) < 1.5,
            "a loud voice is never pushed into distortion"
        );
    }

    /// Whatever the gain does, what multiplied each sample is what divides it later.
    #[test]
    fn level_is_given_back() {
        let (hop, latency) = (320, 704);
        let mut level = Level::new(latency);
        let mut line = std::collections::VecDeque::from(vec![0.0f32; latency]);
        let mut loud = 0.0f32;
        for k in 0..6_000 {
            let size = if k % 4_000 < 2_000 { 0.3 } else { 0.003 };
            let x: Vec<f32> = (0..hop)
                .map(|i| ((k * hop + i) as f64 * 0.05).sin() as f32 * size)
                .collect();
            let to = level.next(&x);
            for (i, v) in x.iter().enumerate() {
                let gain = level.gain + (to - level.gain) * (i + 1) as f32 / hop as f32;
                let old = level.swap(gain);
                loud = loud.max(gain);
                line.push_back(v * gain);
                let y = line.pop_front().unwrap() / old;
                let n = (k * hop + i) as i64 - latency as i64;
                if n >= 0 {
                    let was = if (n as usize / hop) % 4_000 < 2_000 {
                        0.3
                    } else {
                        0.003
                    };
                    assert!((y - (n as f64 * 0.05).sin() as f32 * was).abs() < 1e-4);
                }
            }
            level.gain = to;
        }
        assert!(loud > 2.0, "a quiet voice is raised: {loud}");
    }
}
