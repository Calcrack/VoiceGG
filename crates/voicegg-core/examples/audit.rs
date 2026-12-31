//! sound.json-ish args: low comp body clar vol  in.f32 out.f32
use voicegg_core::sound::{Finish, Sound};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<i8>().unwrap();
    let s = Sound {
        low_cut: n(1) != 0,
        compressor: n(2) as u8,
        body: n(3),
        clarity: n(4),
        volume: n(5),
        soft_s: std::env::var("SS").is_ok(),
        ..Default::default()
    };
    let b = std::fs::read(&a[6]).unwrap();
    let mut x: Vec<f32> = b
        .chunks(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    let mut f = Finish::default();
    let t = std::time::Instant::now();
    for h in x.chunks_mut(512) {
        f.run(&s, true, h);
    }
    eprintln!(
        "{:.4} ms por 10 ms",
        t.elapsed().as_secs_f64() * 1e3 / (x.len() as f64 / 480.0)
    );
    std::fs::write(
        &a[7],
        x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
    )
    .unwrap();
}
