//! Lists the programs recording from each microphone right now. Opens no microphone itself.
//! Useful before replacing a running copy: it shows whether a call is using the cable.
use voicegg_windows::{Com, devices};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{HSTRING, Interface, Result};

fn main() -> Result<()> {
    let _com = Com::new()?;
    let all: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    let mut list: Vec<_> = devices::microphones()?
        .into_iter()
        .map(|m| (m.name, m.id))
        .collect();
    if let Some(c) = devices::cable()? {
        list.push((c.name, c.microphone));
    }
    list.sort();
    list.dedup();
    for (name, id) in list {
        unsafe {
            let device = all.GetDevice(&HSTRING::from(id))?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for i in 0..sessions.GetCount()? {
                let s = sessions.GetSession(i)?;
                if s.GetState()? == AudioSessionStateActive {
                    let id = s.cast::<IAudioSessionControl2>()?.GetProcessId()?;
                    println!("{name}: process {id}");
                }
            }
        }
    }
    Ok(())
}
