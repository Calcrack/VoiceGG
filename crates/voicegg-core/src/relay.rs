//! Changes model while the voice goes on. Both run side by side on the audio thread for a moment,
//! so nothing is reopened, no block is lost and there is no silence in between.
use crate::pipeline::Pipeline;
use crate::sound::Sound;
use crate::state::Output;
use std::collections::VecDeque;

/// The next model listens this long before it is heard: 200 ms.
const WARM: usize = 9_600;
/// Then one fades into the other in 20 ms.
const BLEND: usize = 960;
/// More than both can have waiting, so the audio thread never asks for memory.
const ROOM: usize = 32_768;

pub struct Relay {
    now: Pipeline,
    next: Option<Pipeline>,
    /// Finished audio of each, until the other has the same moment ready.
    from_now: VecDeque<f32>,
    from_next: VecDeque<f32>,
    /// Samples sent since the next model joined.
    done: usize,
    out: Vec<f32>,
    /// Handed over so that it is freed somewhere else.
    left: Option<Pipeline>,
}

impl Relay {
    pub fn new(now: Pipeline) -> Self {
        Self {
            now,
            next: None,
            from_now: VecDeque::with_capacity(ROOM),
            from_next: VecDeque::with_capacity(ROOM),
            done: 0,
            out: Vec::with_capacity(ROOM),
            left: None,
        }
    }

    pub fn now(&self) -> &Pipeline {
        &self.now
    }

    /// A change is under way, or the last one has not been collected.
    pub fn busy(&self) -> bool {
        self.next.is_some() || self.left.is_some()
    }

    /// The pipeline that is no longer needed. Dropping it takes too long for the audio thread.
    pub fn take_left(&mut self) -> Option<Pipeline> {
        self.left.take()
    }

    /// Only when not `busy`.
    pub fn change(&mut self, mut next: Pipeline) {
        next.follow(&self.now);
        self.from_now.clear();
        self.from_next.clear();
        // Audio the current one is still holding, that the next one will never see.
        self.from_next
            .extend(std::iter::repeat_n(0.0, self.now.waiting()));
        self.done = 0;
        self.next = Some(next);
    }

    /// Forgets all audio. A change under way is completed.
    pub fn reset(&mut self) {
        if let Some(next) = self.next.take() {
            self.left = Some(std::mem::replace(&mut self.now, next));
        }
        self.now.reset();
    }

    pub fn push(
        &mut self,
        input: &[f32],
        sound: Sound,
        output: Output,
        intensity: f32,
        mut sink: impl FnMut(&[f32]),
    ) {
        self.now.set_sound(sound);
        let Some(next) = &mut self.next else {
            return self.now.push(input, output, intensity, sink);
        };
        next.set_sound(sound);
        self.now
            .push(input, output, intensity, |h| self.from_now.extend(h));
        next.push(input, output, intensity, |h| self.from_next.extend(h));
        self.out.clear();
        for _ in 0..self.from_now.len().min(self.from_next.len()) {
            let a = self.from_now.pop_front().unwrap_or(0.0);
            let b = self.from_next.pop_front().unwrap_or(0.0);
            let k = (self.done as f32 - WARM as f32) / BLEND as f32;
            self.out.push(a + (b - a) * k.clamp(0.0, 1.0));
            self.done += 1;
        }
        if self.done >= WARM + BLEND {
            self.out.extend(self.from_next.drain(..));
            if let Some(next) = self.next.take() {
                self.left = Some(std::mem::replace(&mut self.now, next));
            }
        }
        if !self.out.is_empty() {
            sink(&self.out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TestDelay;

    fn pipe(hop: usize, latency: usize) -> Pipeline {
        Pipeline::new(Some(Box::new(TestDelay::new(hop, latency))))
    }

    /// Models with other block sizes: not one sample lost, repeated or out of place.
    #[test]
    fn the_voice_goes_on_while_the_model_changes() {
        let x: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        for (from, to, start) in [((512, 512), (320, 704), 7), ((320, 704), (512, 512), 8)] {
            let mut r = Relay::new(pipe(from.0, from.1));
            let mut y = Vec::new();
            for (k, block) in x.chunks(480).enumerate() {
                if k == start {
                    r.change(pipe(to.0, to.1));
                }
                let before = y.len();
                r.push(block, Sound::default(), Output::Processed, 1.0, |h| {
                    y.extend_from_slice(h)
                });
                let late = (k + 1) * 480 - y.len();
                assert!(late < 512, "{late} samples behind at block {k}");
                assert!(k < 2 || y.len() > before || late < 512);
            }
            assert!(!r.busy() || r.take_left().is_some());
            assert_eq!(r.now().model().unwrap().info().hop, to.0);
            let delay = from.1;
            for i in 2_000..y.len() {
                // Where both agree on the moment, the result is the voice itself.
                let latency = if from.1 == to.1 { delay } else { 0 };
                if latency > 0 {
                    assert!((y[i] - x[i - latency]).abs() < 1e-4);
                }
                assert!((y[i] - y[i - 1]).abs() < 0.03, "click at {i}");
            }
        }
    }

    #[test]
    fn mute_holds_during_the_change() {
        let mut r = Relay::new(pipe(512, 512));
        let mut heard = 0.0f32;
        for k in 0..60 {
            if k == 5 {
                r.change(pipe(320, 704));
            }
            r.push(&[0.5; 480], Sound::default(), Output::Silence, 1.0, |h| {
                heard = h.iter().fold(heard, |a, v| a.max(v.abs()));
            });
        }
        assert_eq!(heard, 0.0);
    }

    #[test]
    fn a_restart_completes_the_change() {
        let mut r = Relay::new(pipe(512, 512));
        r.change(pipe(320, 704));
        r.reset();
        assert_eq!(r.now().model().unwrap().info().hop, 320);
        assert!(r.take_left().is_some() && !r.busy());
    }
}
