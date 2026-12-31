//! The whole chain in real time without any device: a 10 ms "microphone", the model, and a 10 ms
//! "cable", at the priority of the real ones. All of it, and the load, stays on one core of the
//! PC, so it can run while somebody works. stress <seconds> <rivals> <priority> <change every s>
use open_models::{FastEnhancer, Voice};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use voicegg_core::drift::DriftBuffer;
use voicegg_core::pipeline::Pipeline;
use voicegg_core::relay::Relay;
use voicegg_core::{sound::Sound, state::Output, timing::Histogram};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> isize;
    fn GetCurrentProcess() -> isize;
    fn SetProcessAffinityMask(process: isize, mask: usize) -> i32;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
    fn CreateWaitableTimerExW(a: *const u8, name: *const u16, flags: u32, access: u32) -> isize;
    fn SetWaitableTimer(
        timer: isize,
        due: *const i64,
        period: i32,
        routine: *const u8,
        arg: *const u8,
        resume: i32,
    ) -> i32;
    fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
}
#[link(name = "avrt")]
unsafe extern "system" {
    fn AvSetMmThreadCharacteristicsW(task: *const u16, index: *mut u32) -> isize;
}

/// As the real threads: "Pro Audio", woken by a precise clock.
struct Clock(isize);
impl Clock {
    fn new() -> Self {
        let name: Vec<u16> = "Pro Audio\0".encode_utf16().collect();
        unsafe { AvSetMmThreadCharacteristicsW(name.as_ptr(), &mut 0) };
        Self(unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 2, 0x1F_0003) })
    }
    fn until(&self, t: Instant) {
        let left = t.saturating_duration_since(Instant::now());
        let due = -(left.as_nanos() as i64 / 100).max(1);
        let none = std::ptr::null();
        unsafe {
            SetWaitableTimer(self.0, &due, 0, none, none, 0);
            WaitForSingleObject(self.0, 1_000);
        }
    }
}

fn main() {
    let a: Vec<i32> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let [seconds, rivals, priority, every] = a[..] else {
        panic!("four numbers")
    };
    unsafe { SetProcessAffinityMask(GetCurrentProcess(), 0b11 << 12) };
    let stop = AtomicBool::new(false);
    let (cuts, most_held) = (AtomicU64::new(0), AtomicU64::new(0));
    let (work, late, held) = (
        Histogram::new(0.05),
        Histogram::new(0.25),
        Histogram::new(0.5),
    );
    let (mut tx, mut rx) = rtrb::RingBuffer::<f32>::new(9_600);
    let (send, new) = mpsc::sync_channel::<Pipeline>(1);
    let (give, old) = mpsc::sync_channel::<Pipeline>(4);
    let load = |v| Pipeline::new(Some(Box::new(FastEnhancer::new(v).unwrap())));
    let step = Duration::from_millis(10);
    let total = seconds as u32 * 100;
    std::thread::scope(|s| {
        for _ in 0..rivals {
            s.spawn(|| {
                unsafe { SetThreadPriority(GetCurrentThread(), priority) };
                let mut big = vec![1u64; 1 << 20]; // 8 MB: it fights for the caches too
                let mut k = 0usize;
                while !stop.load(Relaxed) {
                    k = (k * 25_214_903 + 11) & (big.len() - 1);
                    big[k] = big[k].wrapping_mul(3);
                }
            });
        }
        let mut relay = Relay::new(load(Voice::Medium));
        let start = Instant::now() + Duration::from_millis(50);
        let (held, cuts, most_held) = (&held, &cuts, &most_held);
        s.spawn(move || {
            let clock = Clock::new();
            let mut buffer = DriftBuffer::new(1_200).adaptive(2_880);
            let mut out = [0.0; 480];
            for k in 0..total {
                clock.until(start + step * k + Duration::from_millis(3));
                while let Ok(x) = rx.pop() {
                    buffer.write(&[x]);
                }
                if buffer.running() {
                    held.add(buffer.fill() as f32 / 48.0);
                }
                buffer.read(&mut out);
                let n = buffer.underruns + buffer.overruns;
                if cuts.swap(n, Relaxed) != n {
                    println!("  cut at {:.2} s", f64::from(k) / 100.0);
                }
                most_held.fetch_max(buffer.target() as u64, Relaxed);
            }
        });
        s.spawn(move || {
            let mut k = 0;
            if every == 0 {
                return;
            }
            loop {
                std::thread::sleep(Duration::from_secs(every as u64));
                k += 1;
                let v = [Voice::Medium, Voice::Tono][k % 2];
                if send.send(load(v)).is_err() {
                    break;
                }
                while old.try_recv().is_ok() {}
            }
        });
        let clock = Clock::new();
        let voice: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 * 0.02).sin() * 0.2 * (i as f32 * 0.0004).sin())
            .collect();
        let mut changes = 0;
        for k in 0..total {
            let due = start + step * k;
            clock.until(due);
            let ms = (Instant::now() - due).as_secs_f32() * 1e3;
            late.add(ms);
            if ms > 5.0 {
                println!("  woke {ms:.1} ms late at {:.2} s", f64::from(k) / 100.0);
            }
            let t = Instant::now();
            if let Some(p) = relay.take_left() {
                let _ = give.try_send(p);
            }
            if !relay.busy()
                && let Ok(p) = new.try_recv()
            {
                changes += 1;
                relay.change(p);
            }
            let at = k as usize % 100 * 480;
            let x = &voice[at..at + 480];
            relay.push(x, Sound::default(), Output::Processed, 1.0, |h| {
                h.iter().for_each(|&v| tx.push(v).unwrap_or(()));
            });
            let ms = t.elapsed().as_secs_f32() * 1e3;
            work.add(ms);
            if ms > 8.0 {
                println!("  {ms:.1} ms of work at {:.2} s", f64::from(k) / 100.0);
            }
        }
        stop.store(true, Relaxed);
        drop(new);
        println!(
            "rivals {rivals} priority {priority}  {seconds} s  changes {changes}  cuts {}  cushion {} ms",
            cuts.load(Relaxed),
            most_held.load(Relaxed) / 48
        );
    });
    for (name, h) in [("late to wake", &late), ("work", &work), ("held", &held)] {
        let s = h.spread();
        println!(
            "  {name:13} p50 {:6.2}  p95 {:6.2}  p99 {:6.2} ms",
            s.p50, s.p95, s.p99
        );
    }
}
