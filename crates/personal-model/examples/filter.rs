//! filter <dll> <in.f32> <out.f32> [quiet]: raw 48 kHz mono f32, for checking against a reference.
use personal_model::PersonalModel;
use std::{fs, path::Path, time::Instant};
use voicegg_core::{pipeline::Pipeline, state::Output};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let x: Vec<f32> = fs::read(&a[2])
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let mut p = Pipeline::new(Some(Box::new(
        PersonalModel::load(Path::new(&a[1])).unwrap(),
    )));
    p.set_sound(voicegg_core::sound::Sound {
        quiet_voice: a.len() > 4,
        ..Default::default()
    });
    let (mut y, mut times) = (Vec::new(), Vec::new());
    for block in x.chunks(512) {
        let t = Instant::now();
        p.push(block, Output::Processed, 1.0, |h| {
            y.extend(h.iter().flat_map(|v| v.to_le_bytes()))
        });
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    assert!(!p.model_failed());
    times.sort_by(f64::total_cmp);
    let q = |f: f64| times[(times.len() as f64 * f) as usize];
    println!(
        "ms per 10.67 ms block: p50 {:.2} p95 {:.2} p99 {:.2}",
        q(0.5),
        q(0.95),
        q(0.99)
    );
    fs::write(&a[3], y).unwrap();
}
