//! Keeps latency constant between two devices whose clocks disagree.
//!
//! Two "48 kHz" devices typically differ by tens of ppm. Unchecked, the buffer between them
//! slowly fills or empties. This buffer nudges its read speed to hold a target fill level.

const LEN: usize = 16_384;
/// Largest speed change, 0.2 %: inaudible, far above real clock error.
const MAX_ADJUST: f64 = 0.002;
/// Largest clock error to learn, 0.05 %. Real ones are ten times smaller; more than this is a busy
/// PC, and remembering it would drain the buffer again and again.
const MAX_CLOCK: f64 = 0.000_5;
/// How much the target grows after running dry: 10 ms.
const GROW: f64 = 480.0;
/// Without running dry for this long, half of that is given back.
const CALM: u64 = 48_000 * 600;
/// 5 ms to come back after a cut.
const RAMP: f32 = 1.0 / 240.0;

pub struct DriftBuffer {
    buf: Box<[f32]>,
    written: u64,
    read: f64,
    target: f64,
    /// Limits of the target: it adapts to how late this PC delivers audio.
    range: (f64, f64),
    calm: u64,
    smoothed: f64,
    integral: f64,
    primed: bool,
    /// Last sample given, and how much of the sound is let through: a cut fades, never clicks.
    last: f32,
    gain: f32,
    pub underruns: u64,
    pub overruns: u64,
}

impl DriftBuffer {
    /// `target` is the fill level to hold, in samples. Must exceed the largest block used.
    pub fn new(target: usize) -> Self {
        assert!((8..LEN / 4).contains(&target));
        Self {
            buf: vec![0.0; LEN].into_boxed_slice(),
            written: 0,
            read: 0.0,
            target: target as f64,
            range: (target as f64, target as f64),
            calm: 0,
            smoothed: target as f64,
            integral: 0.0,
            primed: false,
            last: 0.0,
            gain: 0.0,
            underruns: 0,
            overruns: 0,
        }
    }

    /// Lets the target grow up to `ceiling` when the buffer runs dry, and come back later.
    pub fn adaptive(mut self, ceiling: usize) -> Self {
        assert!((self.target as usize..LEN / 4).contains(&ceiling));
        self.range.1 = ceiling as f64;
        self
    }

    /// The delay it holds now, in samples.
    pub fn target(&self) -> usize {
        self.target as usize
    }

    pub fn running(&self) -> bool {
        self.primed
    }

    pub fn fill(&self) -> f64 {
        self.written as f64 - self.read
    }

    pub fn write(&mut self, input: &[f32]) {
        for &x in input {
            self.buf[(self.written % LEN as u64) as usize] = x;
            self.written += 1;
        }
        if self.fill() > (self.target * 3.0).min(LEN as f64 - 8.0) {
            // Bounded latency beats completeness: jump back to the target.
            self.overruns += 1;
            self.read = self.written as f64 - self.target;
            self.smoothed = self.target;
        }
    }

    pub fn read(&mut self, output: &mut [f32]) {
        if !self.primed {
            if self.fill() < self.target {
                return self.fade(output);
            }
            self.primed = true;
            self.gain = 0.0;
            self.read = self.written as f64 - self.target;
            self.smoothed = self.target;
        }
        self.calm += output.len() as u64;
        if self.calm >= CALM {
            self.calm = 0;
            self.target = (self.target - GROW / 2.0).max(self.range.0);
        }
        // Slow PI loop: ignores block jitter, follows clock error.
        self.smoothed += (self.fill() - self.smoothed) * 0.01;
        let error = (self.smoothed - self.target) / self.target;
        self.integral = (self.integral + error * 2e-6).clamp(-MAX_CLOCK, MAX_CLOCK);
        let step = 1.0 + (error * 1e-3 + self.integral).clamp(-MAX_ADJUST, MAX_ADJUST);
        for i in 0..output.len() {
            if self.fill() < 4.0 {
                self.underruns += 1;
                self.target = (self.target + GROW).min(self.range.1);
                self.calm = 0;
                self.primed = false;
                return self.fade(&mut output[i..]);
            }
            self.gain = (self.gain + RAMP).min(1.0);
            self.last = self.interpolate() * self.gain;
            output[i] = self.last;
            self.read += step;
        }
    }

    /// Nothing to play: dies away within 5 ms.
    fn fade(&mut self, output: &mut [f32]) {
        for y in output {
            self.last = if self.last.abs() < 1e-5 {
                0.0
            } else {
                self.last * 0.97
            };
            *y = self.last;
        }
    }

    /// Cubic Hermite around the read position.
    fn interpolate(&self) -> f32 {
        let base = self.read as u64;
        let t = (self.read - base as f64) as f32;
        let at = |k: u64| self.buf[(k % LEN as u64) as usize];
        let (a, b, c, d) = (
            at(base.saturating_sub(1)),
            at(base),
            at(base + 1),
            at(base + 2),
        );
        let m0 = (c - a) * 0.5;
        let m1 = (d - b) * 0.5;
        let e = c - b;
        b + t * (m0 + t * (3.0 * e - 2.0 * m0 - m1 + t * (m0 + m1 - 2.0 * e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simulates a producer running `ppm` fast against a 480-sample consumer.
    fn simulate(ppm: f64, seconds: usize) -> (DriftBuffer, f64, f64) {
        let mut b = DriftBuffer::new(1_440);
        let (mut owed, mut out) = (0.0, [0.0; 480]);
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let block = [0.1; 512];
        for k in 0..seconds * 100 {
            owed += 480.0 * (1.0 + ppm * 1e-6);
            while owed >= 512.0 {
                b.write(&block);
                owed -= 512.0;
            }
            b.read(&mut out);
            if k > 6_000 {
                lo = lo.min(b.fill());
                hi = hi.max(b.fill());
            }
        }
        (b, lo, hi)
    }

    #[test]
    fn latency_stays_bounded_over_a_long_call() {
        for ppm in [-300.0, -50.0, 0.0, 50.0, 300.0] {
            let (b, lo, hi) = simulate(ppm, 1_800);
            assert_eq!((b.underruns, b.overruns), (0, 0), "{ppm} ppm");
            assert!(lo > 300.0 && hi < 2_900.0, "{ppm} ppm: fill {lo}..{hi}");
        }
    }

    #[test]
    fn stall_recovers_to_target_instead_of_accumulating_delay() {
        let mut b = DriftBuffer::new(1_440);
        b.write(&[0.1; 1_440]);
        b.read(&mut [0.0; 480]);
        for _ in 0..50 {
            b.write(&[0.1; 480]); // consumer frozen for half a second
        }
        assert!(b.overruns > 0);
        assert!(b.fill() <= 1_440.0 * 3.0);
    }

    /// A busy PC: every second a block arrives late, up to 40 ms.
    fn busy(mut b: DriftBuffer, seconds: usize) -> DriftBuffer {
        let mut late = 0;
        for k in 0..seconds * 100 {
            if k % 100 == 50 {
                late = 1 + (k / 100) % 4; // blocks of 10 ms held back, then delivered together
            }
            if late == 0 {
                b.write(&[0.1; 480]);
            } else {
                late -= 1;
                if late == 0 {
                    b.write(&[0.1; 480 * 4][..480 * (1 + (k / 100) % 4)]);
                }
            }
            b.read(&mut [0.0; 480]);
        }
        b
    }

    #[test]
    fn a_busy_pc_stops_cutting_the_voice() {
        let fixed = busy(DriftBuffer::new(1_200), 300);
        let grown = busy(DriftBuffer::new(1_200).adaptive(2_880), 300);
        assert!(fixed.underruns > 50, "fixed: {}", fixed.underruns);
        assert!(grown.underruns <= 4, "adaptive: {}", grown.underruns);
        assert!(grown.target() <= 2_880);
    }

    /// Late audio is not a clock error. Learning it as one kept cutting after the PC calmed down.
    #[test]
    fn a_busy_spell_leaves_no_cuts_behind() {
        let mut b = DriftBuffer::new(1_200);
        let (mut owed, mut before) = (0, 0);
        const BUSY: usize = 100 * 300;
        for k in 0..BUSY + 100 * 600 {
            owed += 480;
            while owed >= 512 {
                b.write(&[0.1; 512]);
                owed -= 512;
            }
            if k == BUSY {
                before = b.underruns + b.overruns;
            }
            // While busy, the output misses its turn once a second.
            if k >= BUSY || k % 100 != 0 {
                b.read(&mut [0.0; 480]);
            }
        }
        let after = b.underruns + b.overruns - before;
        assert_eq!(after, 0, "cuts on a calm PC");
    }

    #[test]
    fn extra_delay_is_given_back_when_the_pc_calms_down() {
        let mut b = busy(DriftBuffer::new(1_200).adaptive(2_880), 60);
        assert!(b.target() > 1_200);
        let before = b.underruns;
        for _ in 0..100 * 60 * 90 {
            b.write(&[0.1; 480]);
            b.read(&mut [0.0; 480]);
        }
        assert_eq!((b.target(), b.underruns), (1_200, before));
        assert!((b.fill() - 720.0).abs() < 300.0, "fill {}", b.fill());
    }

    #[test]
    fn a_cut_does_not_click() {
        let mut b = DriftBuffer::new(960);
        let (mut n, mut y) = (0, vec![0.0]);
        for k in 0..60 {
            if !(20..24).contains(&k) {
                b.write(
                    &(n..n + 480)
                        .map(|i| (i as f32 * 0.03).sin() * 0.5)
                        .collect::<Vec<_>>(),
                );
            }
            n += 480;
            let mut o = [0.0; 480];
            b.read(&mut o);
            y.extend(o);
        }
        assert!(b.underruns > 0);
        let step = y
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(step < 0.03, "step of {step}");
    }

    #[test]
    fn empty_buffer_outputs_silence() {
        let mut b = DriftBuffer::new(960);
        let mut o = [1.0; 480];
        b.read(&mut o);
        assert!(o.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn interpolation_preserves_a_voice_band_tone() {
        let mut b = DriftBuffer::new(1_440);
        let (mut n, mut y) = (0, vec![]);
        for _ in 0..200 {
            let x: Vec<f32> = (0..480).map(|i| ((n + i) as f32 * 0.13).sin()).collect(); // ~1 kHz
            n += 480;
            b.write(&x);
            let mut o = [0.0; 480];
            b.read(&mut o);
            y.extend(o);
        }
        let tail = &y[48_000..];
        let rms = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt();
        assert!(
            (rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
            "rms {rms}"
        );
    }
}
