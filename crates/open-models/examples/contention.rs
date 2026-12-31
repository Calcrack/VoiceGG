//! Does loading a model make the running one wait? The loader shares one processor with a busy
//! thread, as it would with a game, so Windows pauses it now and then. Uses two processors.
use open_models::{FastEnhancer, Voice};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use voicegg_core::model::NoiseModel;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> isize;
    fn SetThreadAffinityMask(thread: isize, mask: usize) -> usize;
}

fn only_on(processor: usize) {
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << processor) };
}

fn main() {
    let seconds = std::env::args().nth(1).map_or(20, |s| s.parse().unwrap());
    let stop = AtomicBool::new(false);
    for loading in [false, true] {
        stop.store(false, Relaxed);
        std::thread::scope(|s| {
            s.spawn(|| {
                only_on(14);
                while !stop.load(Relaxed) {
                    std::hint::spin_loop();
                }
            });
            s.spawn(|| {
                only_on(14);
                while loading && !stop.load(Relaxed) {
                    drop(FastEnhancer::new(Voice::Tono).unwrap());
                }
            });
            let mut m = FastEnhancer::new(Voice::Medium).unwrap();
            only_on(12);
            let (x, mut y) = ([0.01; 320], [0.0; 320]);
            let mut took = Vec::new();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(seconds) {
                std::thread::sleep(Duration::from_millis(5));
                let t = Instant::now();
                m.process(&x, &mut y).unwrap();
                took.push(t.elapsed().as_secs_f64() * 1e3);
            }
            stop.store(true, Relaxed);
            took.sort_by(f64::total_cmp);
            let p = |q: f64| took[((took.len() - 1) as f64 * q) as usize];
            println!(
                "loading beside: {loading:5}  blocks {}  p50 {:.2}  p95 {:.2}  p99 {:.2}  max {:.2} ms",
                took.len(),
                p(0.5),
                p(0.95),
                p(0.99),
                p(1.0)
            );
        });
    }
}
