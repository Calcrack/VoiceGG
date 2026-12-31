//! clean <m|t> <in.f32> <out.f32>: raw 48 kHz mono f32, for checking against a reference.
use open_models::{FastEnhancer, Voice};
use std::fs;
use voicegg_core::{pipeline::Pipeline, state::Output};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size = match a[1].as_str() {
        "m" => Voice::Medium,
        "9" => Voice::Medium9,
        "s" => Voice::Small,
        _ => Voice::Tono,
    };
    let bytes = fs::read(&a[2]).unwrap();
    let x: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let mut p = Pipeline::new(Some(Box::new(FastEnhancer::new(size).unwrap())));
    let mut y = Vec::new();
    for block in x.chunks(480) {
        p.push(block, Output::Processed, 1.0, |h| {
            y.extend(h.iter().flat_map(|v| v.to_le_bytes()))
        });
    }
    assert!(!p.model_failed());
    fs::write(&a[3], y).unwrap();
}
