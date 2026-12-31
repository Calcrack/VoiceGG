//! Measures the delay of the whole local chain with real devices: the same sound, taken from the
//! microphone and from VoiceGG's virtual microphone, on the clock Windows stamps them with. So it
//! includes capture, the model, every buffer and the virtual cable, and not Discord or the network.
//!
//! Clap or speak loudly a few times while it runs. Choose "Without AI" in VoiceGG first to also
//! measure claps, which the AI removes; with it, speak. Both microphones are kept in memory
//! only, for these seconds. Run it: cargo run --release -p voicegg-windows --example latency
use std::sync::mpsc;
use voicegg_windows::capture::{self, Event};
use voicegg_windows::{Com, devices};

const SECONDS: usize = 20;
/// One value per millisecond.
const MS: i64 = 10_000;

/// Loudness of each millisecond, placed by when it was recorded.
fn envelope(id: &str, from: i64) -> Result<Vec<f32>, voicegg_windows::Error> {
    let _com = Com::new()?;
    let mut sum = vec![0.0f32; SECONDS * 1_000];
    capture::run(id, |event| {
        if let Event::Audio {
            samples, recorded, ..
        } = event
        {
            for (i, x) in samples.iter().enumerate() {
                let at = recorded + (i as i64 * 10_000_000) / 48_000 - from;
                if at >= 0 && ((at / MS) as usize) < sum.len() {
                    sum[(at / MS) as usize] += x * x;
                }
            }
        }
        capture::now() - from < SECONDS as i64 * 1_000 * MS
    })?;
    Ok(sum.iter().map(|x| x.sqrt()).collect())
}

/// Delay of `b` behind `a`, and how alike they are there (1 is identical).
fn delay(a: &[f32], b: &[f32]) -> (usize, f32) {
    let centred = |x: &[f32]| {
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        x.iter().map(|v| v - mean).collect::<Vec<_>>()
    };
    let (a, b) = (centred(a), centred(b));
    let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    (0..500)
        .map(|d| {
            let n = a.len() - d;
            let both: f32 = a[..n].iter().zip(&b[d..]).map(|(a, b)| a * b).sum();
            let norm = (power(&a[..n]) * power(&b[d..])).sqrt().max(1e-12);
            (d, both / norm)
        })
        .fold((0, 0.0), |best, x| if x.1 > best.1 { x } else { best })
}

fn main() -> Result<(), voicegg_windows::Error> {
    let _com = Com::new()?;
    let cable = devices::cable()?.expect("no virtual microphone");
    let mics = devices::microphones()?;
    let wanted = std::env::args().nth(1);
    let mic = mics
        .iter()
        .filter(|d| d.id != cable.microphone && !d.is_virtual)
        .find(|d| wanted.as_ref().is_none_or(|w| d.name.contains(w.as_str())))
        .or(mics.first())
        .expect("no microphone");
    println!("From:  {}\nTo:    {}", mic.name, cable.name);
    println!("Clap or speak during {SECONDS} seconds...");
    let from = capture::now() + 500 * MS;
    let (tx, rx) = mpsc::channel();
    let (input, output) = (mic.id.clone(), cable.microphone.clone());
    let other = std::thread::spawn(move || tx.send(envelope(&output, from)));
    let a = envelope(&input, from)?;
    let b = rx.recv().expect("capture stopped")?;
    let _ = other.join();
    // Four stretches, to see the spread and not just one number.
    let mut found = Vec::new();
    for (k, (a, b)) in a.chunks(5_000).zip(b.chunks(5_000)).enumerate() {
        let (ms, alike) = delay(a, b);
        println!(
            "  {:2}-{:2} s: {ms} ms (likeness {alike:.2})",
            k * 5,
            k * 5 + 5
        );
        if alike > 0.6 {
            found.push(ms);
        }
    }
    found.sort_unstable();
    match found.as_slice() {
        [] => println!("Nothing matched. Is VoiceGG on, unmuted, and were there sounds?"),
        all => println!(
            "Delay: median {} ms, from {} to {} ms",
            all[all.len() / 2],
            all[0],
            all[all.len() - 1]
        ),
    }
    Ok(())
}
