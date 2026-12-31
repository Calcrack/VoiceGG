//! Optional finishing touches, applied to the cleaned voice only. They add no delay, and with
//! everything at rest they are not run at all: the voice stays exactly as the model left it.
use serde::{Deserialize, Serialize};

pub const GAMING: usize = 1;
pub const STREAM: usize = 2;
const RATE: f32 = 48_000.0;
/// Largest tone or volume change, in dB, either way.
pub const TONE: i8 = 6;
pub const VOLUME: i8 = 12;
/// Compressor strengths: threshold in dB, ratio, and dB given back afterwards.
const STRENGTHS: [(f32, f32, f32); 3] = [(-26.0, 2.0, 4.0), (-30.0, 3.0, 8.0), (-34.0, 4.0, 12.0)];
/// Nothing leaves louder than this: -1 dB.
const CEILING: f32 = 0.891;
/// S sounds may reach this part of the voice's peaks, and are never cut below this much.
const S_SHARE: f32 = 0.12;
const S_LEAST: f32 = 0.35;
const RAMP: f32 = 1.0 / 480.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// Raises a quiet voice before the model and undoes it afterwards.
    pub quiet_voice: bool,
    /// Removes rumble and desk knocks below the voice.
    pub low_cut: bool,
    /// 0 is off, then the three strengths.
    pub compressor: u8,
    pub body: i8,
    pub clarity: i8,
    /// Holds back S sounds, which a compressor makes stand out.
    pub soft_s: bool,
    pub volume: i8,
}

impl Sound {
    /// Starting points, checked with a speech intelligibility measure over game noise. The volume
    /// and the help for quiet voices belong to each person and microphone, so they are kept.
    pub fn profile(self, which: usize) -> Self {
        let kept = Self {
            quiet_voice: self.quiet_voice,
            volume: self.volume,
            ..Self::default()
        };
        match which {
            GAMING => Self {
                low_cut: true,
                compressor: 2,
                clarity: 3,
                soft_s: true,
                ..kept
            },
            STREAM => Self {
                low_cut: true,
                compressor: 1,
                body: 2,
                clarity: 1,
                soft_s: true,
                ..kept
            },
            _ => kept,
        }
    }

    /// Which profile this is, if any.
    pub fn profile_in_use(self) -> Option<usize> {
        [0, GAMING, STREAM]
            .into_iter()
            .find(|p| self.profile(*p) == self)
    }

    /// These adjustments with the volume and the help for quiet voices of another set.
    pub fn over(self, other: Self) -> Self {
        Self {
            quiet_voice: other.quiet_voice,
            volume: other.volume,
            ..self
        }
    }

    pub fn limited(self) -> Self {
        Self {
            compressor: self.compressor.min(STRENGTHS.len() as u8),
            body: self.body.clamp(-TONE, TONE),
            clarity: self.clarity.clamp(-TONE, TONE),
            volume: self.volume.clamp(-VOLUME, VOLUME),
            ..self
        }
    }

    /// Nothing to do after the model.
    fn rests(&self) -> bool {
        let quiet_voice = self.quiet_voice;
        *self
            == Self {
                quiet_voice,
                ..Self::default()
            }
    }

    /// One number, so the audio thread can read it without locks.
    pub fn pack(self) -> u64 {
        u64::from_le_bytes([
            self.quiet_voice as u8,
            self.low_cut as u8,
            self.compressor,
            self.body as u8,
            self.clarity as u8,
            self.volume as u8,
            self.soft_s as u8,
            0,
        ])
    }

    pub fn unpack(n: u64) -> Self {
        let [quiet, low, compressor, body, clarity, volume, soft_s, _] = n.to_le_bytes();
        Self {
            quiet_voice: quiet != 0,
            low_cut: low != 0,
            compressor,
            body: body as i8,
            clarity: clarity as i8,
            volume: volume as i8,
            soft_s: soft_s != 0,
        }
        .limited()
    }
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[derive(Clone, Copy)]
enum Shape {
    HighPass,
    /// A gentle hill or dip of that many dB, about two octaves wide.
    Bell(f32),
    /// Only what is around that tone, in phase with it, so it can be subtracted.
    Band,
}

/// Second-order filter, with the well-known formulas of Robert Bristow-Johnson.
#[derive(Default)]
struct Filter {
    c: [f32; 5],
    z: [f32; 2],
}

impl Filter {
    fn tune(&mut self, shape: Shape, hz: f32) {
        let (sin, cos) = (std::f32::consts::TAU * hz / RATE).sin_cos();
        let alpha = sin / std::f32::consts::SQRT_2;

        let (b, a) = match shape {
            Shape::HighPass => {
                let k = (1.0 + cos) / 2.0;
                ([k, -2.0 * k, k], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
            }
            Shape::Band => ([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha]),
            Shape::Bell(db) => {
                let a = 10f32.powf(db / 40.0);
                (
                    [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                    [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
                )
            }
        };
        self.c = [b[0], b[1], b[2], a[1], a[2]].map(|v| v / a[0]);
    }

    fn run(&mut self, x: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = self.c;
        let y = b0 * x + self.z[0];
        self.z[0] = b1 * x - a1 * y + self.z[1];
        self.z[1] = b2 * x - a2 * y;
        y
    }
}

/// Values that glide to where the user puts them, so nothing clicks.
#[derive(Clone, Copy, Default, PartialEq)]
struct Dials {
    body: f32,
    clarity: f32,
    volume: f32,
    threshold: f32,
    slope: f32,
    makeup: f32,
    low_cut: f32,
    soft_s: f32,
}

impl Dials {
    fn of(s: &Sound) -> Self {
        let (threshold, ratio, makeup) = match s.compressor {
            0 => (STRENGTHS[0].0, 1.0, 0.0),
            n => STRENGTHS[n as usize - 1],
        };
        Self {
            body: s.body.into(),
            clarity: s.clarity.into(),
            volume: s.volume.into(),
            threshold,
            slope: 1.0 - 1.0 / ratio,
            makeup,
            low_cut: s.low_cut.into(),
            soft_s: s.soft_s.into(),
        }
    }

    fn glide(&mut self, to: &Self, seconds: f32) {
        let step = |x: &mut f32, to: f32, per_second: f32| {
            *x += (to - *x).clamp(-per_second * seconds, per_second * seconds);
        };
        step(&mut self.body, to.body, 60.0);
        step(&mut self.clarity, to.clarity, 60.0);
        step(&mut self.volume, to.volume, 60.0);
        step(&mut self.threshold, to.threshold, 60.0);
        step(&mut self.slope, to.slope, 5.0);
        step(&mut self.makeup, to.makeup, 60.0);
        step(&mut self.low_cut, to.low_cut, 10.0);
        step(&mut self.soft_s, to.soft_s, 10.0);
    }
}

pub struct Finish {
    now: Dials,
    /// How much of the finished voice is heard. Zero means none of this runs.
    amount: f32,
    low_cut: Filter,
    body: Filter,
    clarity: Filter,
    sharp: Filter,
    /// Peaks of S sounds and of the whole voice, for the softener.
    s_peak: f32,
    voice_peak: f32,
    /// Follows the peaks of each vibration of the voice.
    peak: f32,
    /// What the compressor is doing now, in dB.
    squeeze: f32,
    volume: f32,
    limiter: f32,
}

impl Default for Finish {
    fn default() -> Self {
        Self {
            now: Dials::default(),
            amount: 0.0,
            low_cut: Filter::default(),
            body: Filter::default(),
            clarity: Filter::default(),
            sharp: Filter::default(),
            s_peak: 0.0,
            voice_peak: 0.0,
            peak: 0.0,
            squeeze: 0.0,
            volume: 1.0,
            limiter: 1.0,
        }
    }
}

impl Finish {
    /// `on` is false while the original voice is chosen: that one is never touched.
    pub fn run(&mut self, sound: &Sound, on: bool, voice: &mut [f32]) {
        let wanted = on && !sound.rests();
        if self.amount == 0.0 {
            if !wanted {
                return;
            }
            *self = Self {
                now: Dials::of(sound),
                ..Self::default()
            };
            self.volume = gain(self.now.volume);
            self.tune();
        } else if wanted {
            let (before, to) = (self.now, Dials::of(sound));
            self.now.glide(&to, voice.len() as f32 / RATE);
            if self.now != before {
                self.tune();
            }
        }
        let (attack, release) = (1.0 / (0.002 * RATE), 1.0 / (0.12 * RATE));
        // Holds between two vibrations of a deep voice, so the gain does not ripple.
        let hold = 1.0 - 1.0 / (0.012 * RATE);
        let (s_hold, voice_hold) = (1.0 - 1.0 / (0.008 * RATE), 1.0 - 1.0 / (0.4 * RATE));
        let recover = 1.0 / (0.08 * RATE);
        let volume = gain(self.now.volume);
        let step = (volume - self.volume) / voice.len() as f32;
        let target = if wanted { 1.0 } else { 0.0 };
        for v in voice {
            let low = self.low_cut.run(*v);
            let mut x = *v + (low - *v) * self.now.low_cut;
            x = self.clarity.run(self.body.run(x));

            if self.now.soft_s > 0.0 {
                // Compared with the voice itself, so it works the same at any volume.
                let sharp = self.sharp.run(x);
                self.s_peak = (self.s_peak * s_hold).max(sharp.abs());
                self.voice_peak = (self.voice_peak * voice_hold).max(x.abs());
                let most = S_SHARE * self.voice_peak;
                let keep = (most / self.s_peak.max(most).max(1e-6)).max(S_LEAST);
                x -= sharp * (1.0 - keep) * self.now.soft_s;
            }

            self.peak = (self.peak * hold).max(x.abs());
            let db = 20.0 * self.peak.max(1e-5).log10();
            let over = (db - self.now.threshold).max(0.0);
            // What is given back fades out below the voice, so pauses do not get louder.
            let voiced = ((db + 60.0) / 15.0).clamp(0.0, 1.0);
            let to = self.now.makeup * voiced - over * self.now.slope;
            // The gain falls at once and rises slowly: a word never starts with what the pause had.
            self.squeeze += (to - self.squeeze) * if to < self.squeeze { attack } else { release };
            self.volume += step;
            x *= gain(self.squeeze) * self.volume;

            self.limiter += (1.0 - self.limiter) * recover;
            self.limiter = self.limiter.min(CEILING / x.abs().max(CEILING));
            x *= self.limiter;

            self.amount += (target - self.amount).clamp(-RAMP, RAMP);
            *v += (x - *v) * self.amount;
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn tune(&mut self) {
        self.low_cut.tune(Shape::HighPass, 85.0);
        self.sharp.tune(Shape::Band, 7_000.0);
        self.body.tune(Shape::Bell(self.now.body), 170.0);
        self.clarity.tune(Shape::Bell(self.now.clarity), 3_200.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, size: f32) -> Vec<f32> {
        let step = std::f64::consts::TAU * f64::from(hz) / 48_000.0;
        (0..48_000)
            .map(|i| (i as f64 * step).sin() as f32 * size)
            .collect()
    }

    /// Change in dB for a steady tone, once settled.
    fn change(s: Sound, hz: f32, size: f32) -> f32 {
        let (x, mut y) = (tone(hz, size), tone(hz, size));
        let mut f = Finish::default();
        for hop in y.chunks_mut(480) {
            f.run(&s, true, hop);
        }
        let power = |x: &[f32]| x[24_000..].iter().map(|v| v * v).sum::<f32>();
        10.0 * (power(&y) / power(&x)).log10()
    }

    #[test]
    fn at_rest_or_with_the_original_voice_nothing_changes() {
        let x = tone(300.0, 0.5);
        let busy = Sound {
            compressor: 3,
            volume: 12,
            ..Default::default()
        };
        let quiet = Sound {
            quiet_voice: true,
            ..Default::default()
        };
        for (s, on) in [(Sound::default(), true), (quiet, true), (busy, false)] {
            let mut y = x.clone();
            Finish::default().run(&s, on, &mut y);
            assert_eq!(x, y);
        }
    }

    #[test]
    fn each_control_does_what_it_says() {
        let s = Sound::default;
        let near = |got: f32, want: f32| assert!((got - want).abs() < 0.8, "{got} not {want}");
        let cut = Sound {
            low_cut: true,
            ..s()
        };
        assert!(change(cut, 35.0, 0.1) < -12.0);
        near(change(cut, 300.0, 0.1), 0.0);
        near(change(Sound { body: 6, ..s() }, 170.0, 0.05), 6.0);
        near(change(Sound { body: 6, ..s() }, 25.0, 0.05), 0.0); // rumble stays down
        near(change(Sound { body: 6, ..s() }, 3_000.0, 0.05), 0.0);
        near(change(Sound { clarity: -6, ..s() }, 3_200.0, 0.05), -6.0);
        near(change(Sound { clarity: 6, ..s() }, 15_000.0, 0.05), 0.0);
        near(change(Sound { clarity: 6, ..s() }, 200.0, 0.05), 0.0);
        near(change(Sound { volume: -9, ..s() }, 500.0, 0.05), -9.0);
        let mut before = 0.0;
        for compressor in 1..=3 {
            let c = Sound { compressor, ..s() };
            let gap = change(c, 500.0, 0.01) - change(c, 500.0, 0.5);
            assert!(gap > before + 2.0, "strength {compressor}: {gap}");
            before = gap;
        }
        let c = Sound {
            compressor: 3,
            ..s()
        };
        near(change(c, 500.0, 0.0003), 0.0); // what is left in a pause stays as quiet
    }

    /// A sharp S over the voice comes down; a normal one, at any volume, is not touched.
    #[test]
    fn only_s_sounds_that_stand_out_are_held_back() {
        let s = Sound {
            soft_s: true,
            ..Default::default()
        };
        let left = |size: f32, sharp: f32| {
            let (voice, hiss) = (tone(200.0, size), tone(7_000.0, size * sharp));
            let mut y: Vec<f32> = voice.iter().zip(&hiss).map(|(a, b)| a + b).collect();
            let mut f = Finish::default();
            for hop in y.chunks_mut(480) {
                f.run(&s, true, hop);
            }
            let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
            let rest: Vec<f32> = y.iter().zip(&voice).map(|(a, b)| a - b).collect();
            10.0 * (power(&rest[24_000..]) / power(&hiss[24_000..])).log10()
        };
        for size in [0.5, 0.02] {
            assert!(left(size, 0.05).abs() < 1.0, "{}", left(size, 0.05));
            assert!(left(size, 0.6) < -5.0, "{}", left(size, 0.6));
        }
    }

    /// The first word after a pause must not come in with the gain that the pause had.
    #[test]
    fn the_compressor_narrows_real_speech() {
        let s = Sound {
            compressor: 3,
            ..Default::default()
        };
        let mut y = tone(200.0, 0.4);
        for (i, v) in y.iter_mut().enumerate() {
            *v *= [1.0, 0.0, 0.1, 0.0][i / 4_800 % 4];
        }
        let mut f = Finish::default();
        for hop in y.chunks_mut(480) {
            f.run(&s, true, hop);
        }
        let peak = |k: usize| {
            y[k * 4_800..][..4_800]
                .iter()
                .fold(0f32, |a, v| a.max(v.abs()))
        };
        let (loud, quiet) = (peak(4), peak(6));
        assert!(loud / quiet < 6.0, "it was 10 before: {}", loud / quiet);
        assert!(loud < 0.4, "a shout comes out lower: {loud}");
    }

    #[test]
    fn it_never_clips_and_moving_controls_never_clicks() {
        let loud = Sound {
            low_cut: true,
            compressor: 3,
            body: 6,
            clarity: 6,
            volume: 12,
            ..Default::default()
        };
        let soft = Sound {
            volume: -12,
            body: -6,
            ..Default::default()
        };
        let mut y = tone(200.0, 0.05);
        let mut f = Finish::default();
        for (k, hop) in y.chunks_mut(480).enumerate() {
            let s = [Sound::default(), loud, soft, loud][k / 10 % 4];
            f.run(&s, k % 37 > 5, hop);
        }
        // At the ceiling the tone itself moves 0.023 per sample, and a change in progress adds up
        // to 0.004 plus the limiter. A click would be many times that.
        for w in y.windows(2) {
            assert!((w[1] - w[0]).abs() < 0.04, "click of {}", w[1] - w[0]);
        }
        let mut y = tone(200.0, 1.0);
        let mut f = Finish::default();
        for hop in y.chunks_mut(320) {
            f.run(&loud, true, hop);
        }
        assert!(y[4_800..].iter().all(|v| v.abs() <= CEILING + 1e-3));
    }

    #[test]
    fn packing_keeps_everything_and_limits_nonsense() {
        let s = Sound {
            quiet_voice: true,
            low_cut: true,
            compressor: 2,
            body: -6,
            clarity: 5,
            soft_s: true,
            volume: -12,
        };
        assert_eq!(Sound::unpack(s.pack()), s);
        assert_eq!(Sound::unpack(u64::MAX).compressor, 3);
        assert_eq!(Sound::unpack(Sound::default().pack()), Sound::default());
    }
}
