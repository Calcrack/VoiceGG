//! Event-driven playback of 48 kHz mono f32. Used only to feed a virtual cable.
//!
//! Exclusive mode matters: the stream skips the Windows mixer, which is where screen sharing
//! picks up "PC sound", and no other program can play into the cable at the same time.
use crate::capture::{Owned, Priority, Running, mono_format};
use crate::devices;
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{GUID, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Exclusive,
    Shared,
}

/// Sample layouts to offer in exclusive mode, best first. All stereo, 48 kHz.
#[derive(Clone, Copy)]
enum Layout {
    Float32,
    Int16,
}

fn stereo_format(layout: Layout) -> WAVEFORMATEXTENSIBLE {
    const PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
    const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    const EXTENSIBLE: u16 = 0xfffe;
    let (sub, bytes) = match layout {
        Layout::Float32 => (FLOAT, 4),
        Layout::Int16 => (PCM, 2),
    };
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: EXTENSIBLE,
            nChannels: 2,
            nSamplesPerSec: 48_000,
            nAvgBytesPerSec: 48_000 * 2 * bytes,
            nBlockAlign: 2 * bytes as u16,
            wBitsPerSample: 8 * bytes as u16,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: 8 * bytes as u16,
        },
        dwChannelMask: 3, // front left | front right
        SubFormat: sub,
    }
}

/// `fill` writes the next mono block and returns false to stop. Runs on the calling thread.
pub fn run(id: &str, mode: Mode, fill: impl FnMut(&mut [f32]) -> bool) -> Result<()> {
    match mode {
        Mode::Exclusive => exclusive(id, fill),
        Mode::Shared => shared(id, fill),
    }
}

fn activate(id: &str) -> Result<IAudioClient> {
    unsafe { devices::open(id)?.Activate(CLSCTX_ALL, None) }
}

fn exclusive(id: &str, mut fill: impl FnMut(&mut [f32]) -> bool) -> Result<()> {
    let mut client = activate(id)?;
    let supports = |c: &IAudioClient, l| unsafe {
        c.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &stereo_format(l).Format, None)
            .is_ok()
    };
    let layout = if supports(&client, Layout::Float32) {
        Layout::Float32
    } else {
        Layout::Int16
    };
    let format = stereo_format(layout);
    let mut period = 0;
    unsafe { client.GetDevicePeriod(Some(&mut period), None)? };
    let start = |c: &IAudioClient, period| unsafe {
        c.Initialize(
            AUDCLNT_SHAREMODE_EXCLUSIVE,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            period,
            period,
            &format.Format,
            None,
        )
    };
    if let Err(e) = start(&client, period) {
        if e.code() != AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED {
            return Err(e);
        }
        // Documented recovery: ask for the aligned size and start over with a new client.
        let frames = unsafe { client.GetBufferSize()? };
        period = (10_000_000.0 * f64::from(frames) / 48_000.0).round() as i64;
        client = activate(id)?;
        start(&client, period)?;
    }
    let event = Owned(unsafe { CreateEventW(None, false, false, None)? });
    let render: IAudioRenderClient = unsafe {
        client.SetEventHandle(event.0)?;
        client.GetService()?
    };
    let frames = unsafe { client.GetBufferSize()? };
    let mut mono = vec![0.0f32; frames as usize];
    // The device must have a full buffer before it starts.
    unsafe {
        render.GetBuffer(frames)?;
        render.ReleaseBuffer(frames, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
    }
    let _priority = Priority::raise();
    unsafe { client.Start()? };
    let _running = Running(&client);
    let mut idle = 0;
    loop {
        if unsafe { WaitForSingleObject(event.0, 200) } != WAIT_OBJECT_0 {
            idle += 1;
            if idle > 25 || !fill(&mut []) {
                return Ok(());
            }
            continue;
        }
        idle = 0;
        mono.fill(0.0);
        let go = fill(&mut mono);
        let data = unsafe { render.GetBuffer(frames)? };
        // SAFETY: WASAPI hands us `frames` stereo frames in the layout we initialised.
        unsafe {
            match layout {
                Layout::Float32 => {
                    let out = std::slice::from_raw_parts_mut(data as *mut [f32; 2], mono.len());
                    out.iter_mut().zip(&mono).for_each(|(o, &x)| *o = [x; 2]);
                }
                Layout::Int16 => {
                    let out = std::slice::from_raw_parts_mut(data as *mut [i16; 2], mono.len());
                    out.iter_mut()
                        .zip(&mono)
                        .for_each(|(o, &x)| *o = [(x * 32_767.0) as i16; 2]);
                }
            }
            render.ReleaseBuffer(frames, 0)?;
        }
        if !go {
            return Ok(());
        }
    }
}

fn shared(id: &str, mut fill: impl FnMut(&mut [f32]) -> bool) -> Result<()> {
    let client = activate(id)?;
    let event = Owned(unsafe { CreateEventW(None, false, false, None)? });
    let render: IAudioRenderClient = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_NOPERSIST
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            0,
            0,
            &mono_format(),
            None,
        )?;
        client.SetEventHandle(event.0)?;
        client.GetService()?
    };
    let size = unsafe { client.GetBufferSize()? };
    let _priority = Priority::raise();
    unsafe { client.Start()? };
    let _running = Running(&client);
    let mut idle = 0;
    loop {
        if unsafe { WaitForSingleObject(event.0, 200) } != WAIT_OBJECT_0 {
            idle += 1;
            if idle > 25 || !fill(&mut []) {
                return Ok(());
            }
            continue;
        }
        idle = 0;
        let free = size - unsafe { client.GetCurrentPadding()? };
        if free == 0 {
            continue;
        }
        let data = unsafe { render.GetBuffer(free)? } as *mut f32;
        // SAFETY: WASAPI hands us `free` mono f32 samples until ReleaseBuffer.
        let block = unsafe {
            std::ptr::write_bytes(data, 0, free as usize);
            std::slice::from_raw_parts_mut(data, free as usize)
        };
        let go = fill(block);
        unsafe { render.ReleaseBuffer(free, 0)? };
        if !go {
            return Ok(());
        }
    }
}
