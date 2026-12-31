//! Counts of how long something took, for percentiles. Written by one thread without locks.
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const BINS: usize = 400;

pub struct Histogram {
    /// Milliseconds per bin. The last bin holds everything above.
    width: f32,
    bins: [AtomicU32; BINS],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    pub p50: f32,
    pub p95: f32,
    pub p99: f32,
    pub count: u32,
}

impl Histogram {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            bins: [const { AtomicU32::new(0) }; BINS],
        }
    }

    pub fn add(&self, ms: f32) {
        let bin = (ms / self.width).max(0.0) as usize;
        self.bins[bin.min(BINS - 1)].fetch_add(1, Relaxed);
    }

    pub fn clear(&self) {
        self.bins.iter().for_each(|b| b.store(0, Relaxed));
    }

    pub fn spread(&self) -> Spread {
        let counts: Vec<u32> = self.bins.iter().map(|b| b.load(Relaxed)).collect();
        let count: u32 = counts.iter().sum();
        let at = |q: f32| {
            let mut left = (count as f32 * q) as u32;
            let bin = counts.iter().position(|&n| {
                let here = left < n;
                left = left.saturating_sub(n);
                here
            });
            bin.map_or(0.0, |b| (b as f32 + 0.5) * self.width)
        };
        Spread {
            p50: at(0.5),
            p95: at(0.95),
            p99: at(0.99),
            count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_right_within_a_bin() {
        let h = Histogram::new(0.5);
        assert_eq!(h.spread(), Spread::default());
        (0..1_000).for_each(|i| h.add(i as f32 * 0.1));
        let s = h.spread();
        assert!((s.p50 - 50.0).abs() <= 0.5 && (s.p95 - 95.0).abs() <= 0.5);
        assert!((s.p99 - 99.0).abs() <= 0.5 && s.count == 1_000);
        h.add(1e9);
        h.add(f32::NAN);
        h.clear();
        assert_eq!(h.spread().count, 0);
    }
}
