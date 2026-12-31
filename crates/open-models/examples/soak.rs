//! soak <hours> <voice.f32>: hours of voice without a pause, faster than real time. The same
//! minute must go on sounding the same, cost the same and use the same memory.
use open_models::{FastEnhancer, Voice};
use std::time::Instant;
use voicegg_core::{model::NoiseModel, pipeline::Pipeline, state::Output};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[2]).unwrap();
    let mut x: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    x.truncate(x.len() / 960 * 960); // whole hops, so every turn lines up
    let turns = (a[1].parse::<f64>().unwrap() * 3_600.0 * 48_000.0 / x.len() as f64) as usize;
    let model = FastEnhancer::new(Voice::Medium).unwrap();
    println!(
        "{}: {turns} turns of {} s",
        model.info().name,
        x.len() / 48_000
    );
    let mut p = Pipeline::new(Some(Box::new(model)));
    let (mut first, mut y) = (Vec::new(), Vec::with_capacity(x.len()));
    for turn in 0..turns {
        y.clear();
        let t = Instant::now();
        for b in x.chunks(480) {
            p.push(b, Output::Processed, 1.0, |h| y.extend_from_slice(h));
        }
        let ms = t.elapsed().as_secs_f64() * 1e3 / (x.len() as f64 / 480.0);
        assert!(!p.model_failed() && y.iter().all(|v| v.is_finite()));
        if turn == 1 {
            first.clone_from(&y);
        }
        if turn > 1 && (turn % 10 == 0 || turn + 1 == turns) {
            let gap: f32 = y.iter().zip(&first).map(|(a, b)| (a - b).powi(2)).sum();
            let all: f32 = first.iter().map(|v| v * v).sum();
            let db = 10.0 * (gap / all).max(1e-20).log10();
            println!("turn {turn}: {ms:.2} ms per 10 ms, change {db:.0} dB");
        }
    }
}
