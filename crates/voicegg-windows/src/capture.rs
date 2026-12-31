//! Shared-mode, event-driven microphone capture, delivered as 48 kHz mono f32.
use crate::devices;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
    WaitForSingleObject,
};
use windows::core::{Result, w};

const RATE: u32 = 48_000;
/// 100 ms of room, in units of 100 ns. It adds no delay: packets still come every period, but
/// nothing is lost when Windows is late to wake this thread.
const ROOM: i64 = 1_000_000;
const WAVE_FORMAT_FLOAT: u16 = 3;

pub enum Event<'a> {
    Opened {
        name: &'a str,
    },
    Audio {
        samples: &'a [f32],
        /// When the device recorded the first of them, on the clock of `now`.
        recorded: i64,
        discontinuity: bool,
    },
    /// Nothing arrived for a while; gives the caller a chance to stop.
    Idle,
}

#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// The callback asked to stop.
    Stopped,
    /// The stream is open but the device stopped delivering audio.
    Stalled,
}

pub(crate) fn mono_format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_FLOAT,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

pub(crate) struct Owned(pub HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Priority(Option<HANDLE>);
impl Priority {
    /// Asks the multimedia scheduler for "Pro Audio" priority. Optional: capture works without it.
    pub fn raise() -> Self {
        let mut index = 0;
        Self(unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index) }.ok())
    }
}
impl Drop for Priority {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            let _ = unsafe { AvRevertMmThreadCharacteristics(h) };
        }
    }
}

pub(crate) struct Running<'a>(pub &'a IAudioClient);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Stop() };
    }
}

/// Windows' own clock, in units of 100 ns, the one it stamps recorded audio with.
pub fn now() -> i64 {
    static SECOND: OnceLock<i64> = OnceLock::new();
    let second = *SECOND.get_or_init(|| {
        let mut f = 0;
        let _ = unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    let mut t = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    (i128::from(t) * 10_000_000 / i128::from(second)) as i64
}

/// Runs on the calling thread until `on_event` returns false, the device stalls, or it fails.
pub fn run(id: &str, mut on_event: impl FnMut(Event) -> bool) -> Result<End> {
    let device = devices::open(id)?;
    let name = devices::name_of(&device);
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None)? };
    let event = Owned(unsafe { CreateEventW(None, false, false, None)? });
    let capture: IAudioCaptureClient = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_NOPERSIST
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            ROOM,
            0,
            &mono_format(),
            None,
        )?;
        client.SetEventHandle(event.0)?;
        client.GetService()?
    };
    let silence = vec![0.0f32; unsafe { client.GetBufferSize()? } as usize];
    if !on_event(Event::Opened { name: &name }) {
        return Ok(End::Stopped);
    }
    let _priority = Priority::raise();
    unsafe { client.Start()? };
    let _running = Running(&client);

    let mut last_audio = Instant::now();
    // The first packet is always flagged as a discontinuity; that one is not a glitch.
    let mut first = true;
    loop {
        if unsafe { WaitForSingleObject(event.0, 200) } != WAIT_OBJECT_0 {
            if !on_event(Event::Idle) {
                return Ok(End::Stopped);
            }
            if last_audio.elapsed() > Duration::from_secs(5) {
                return Ok(End::Stalled);
            }
            continue;
        }
        while unsafe { capture.GetNextPacketSize()? } > 0 {
            let (mut data, mut frames, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0u64);
            unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut at))? };
            let n = frames as usize;
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            // SAFETY: WASAPI guarantees `frames` mono f32 samples until ReleaseBuffer.
            let samples = if n == 0 || data.is_null() {
                &[][..]
            } else if silent {
                &silence[..n.min(silence.len())]
            } else {
                unsafe { std::slice::from_raw_parts(data as *const f32, n) }
            };
            let gap = flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0;
            let go = on_event(Event::Audio {
                samples,
                recorded: at as i64,
                discontinuity: gap && !first,
            });
            first = false;
            last_audio = Instant::now();
            unsafe { capture.ReleaseBuffer(frames)? };
            if !go {
                return Ok(End::Stopped);
            }
        }
    }
}
