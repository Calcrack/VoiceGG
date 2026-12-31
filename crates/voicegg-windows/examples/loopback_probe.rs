//! Proves whether "share PC sound" would pick up what VoiceGG plays.
//!
//!   play <exclusive|shared> <seconds> <name|cable>    plays a quiet 1700 Hz tone
//!   listen <seconds>                                  measures that tone with the Windows
//!                                                     process loopback API: every program
//!                                                     except this one, on every device
use std::sync::mpsc;
use std::time::{Duration, Instant};
use voicegg_windows::{Com, devices, render};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Interface, Ref, Result, implement};

const TONE: f32 = 1700.0;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

fn listen(seconds: f32) -> Result<()> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: std::process::id(),
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // Borrowed data: must not be freed by PROPVARIANT, hence ManuallyDrop.
    let mut v = std::mem::ManuallyDrop::new(PROPVARIANT::default());
    let blob = BLOB {
        cbSize: size_of_val(&params) as u32,
        pBlobData: &raw mut params as *mut u8,
    };
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = blob;
    }
    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
    let client: IAudioClient = unsafe {
        let op = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*v),
            &handler,
        )?;
        rx.recv_timeout(Duration::from_secs(5))
            .expect("activation timed out");
        let (mut hr, mut object) = (Default::default(), None);
        op.GetActivateResult(&mut hr, &mut object)?;
        hr.ok()?;
        object.expect("no interface").cast()?
    };
    let format = WAVEFORMATEX {
        wFormatTag: 3,
        nChannels: 2,
        nSamplesPerSec: 48_000,
        nAvgBytesPerSec: 384_000,
        nBlockAlign: 8,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let capture: IAudioCaptureClient = unsafe {
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &format, None)?;
        client.GetService()?
    };
    unsafe { client.Start()? };
    let (mut re, mut im, mut n) = (0.0f64, 0.0f64, 0u64);
    let end = Instant::now() + Duration::from_secs_f32(seconds);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
        while unsafe { capture.GetNextPacketSize()? } > 0 {
            let (mut p, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            unsafe { capture.GetBuffer(&mut p, &mut frames, &mut flags, None, None)? };
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            for i in 0..frames as usize {
                let x = if silent {
                    0.0
                } else {
                    unsafe { *(p as *const f32).add(i * 2) }
                };
                let a = std::f64::consts::TAU * f64::from(TONE) * n as f64 / 48_000.0;
                re += f64::from(x) * a.cos();
                im += f64::from(x) * a.sin();
                n += 1;
            }
            unsafe { capture.ReleaseBuffer(frames)? };
        }
    }
    let level = 2.0 * re.hypot(im) / n.max(1) as f64;
    println!("frames {n}, tone {:.0} dB", 20.0 * (level + 1e-9).log10());
    Ok(())
}

fn play(mode: &str, seconds: f32, name: &str) -> Result<()> {
    let mode = if mode == "exclusive" {
        render::Mode::Exclusive
    } else {
        render::Mode::Shared
    };
    let id = if name == "cable" {
        devices::cable()?.expect("no cable").playback
    } else {
        let out = devices::outputs()?;
        out.into_iter()
            .find(|d| d.name.starts_with(name))
            .expect("device not found")
            .id
    };
    let (mut n, total) = (0u32, (seconds * 48_000.0) as u32);
    render::run(&id, mode, |block| {
        for x in block {
            *x = 0.01 * (std::f32::consts::TAU * (n as f32 * TONE / 48_000.0).fract()).sin();
            n += 1;
        }
        n < total
    })
}

fn main() -> Result<()> {
    let _com = Com::new()?;
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["listen", s] => listen(s.parse().expect("seconds")),
        ["play", mode, s, name] => play(mode, s.parse().expect("seconds"), name),
        _ => panic!("see the comment at the top of this file"),
    }
}
