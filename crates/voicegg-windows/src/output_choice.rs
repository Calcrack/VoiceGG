//! Changes the Windows default speaker.
//!
//! Windows has no public API for this. `IPolicyConfig` is what its own Sound panel uses, and
//! other audio tools rely on it, but Microsoft may change it. So it only runs to undo what the
//! cable installer did or when the user presses a button, and callers must accept failure.
use crate::devices;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result};

const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const INTERFACE: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// Three IUnknown methods and ten we do not use come first.
const SET_DEFAULT_ENDPOINT: usize = 13;

pub fn set_default_output(id: &str) -> Result<()> {
    type SetDefault = unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT;
    let id = HSTRING::from(id);
    unsafe {
        let object: IUnknown = CoCreateInstance(&CLIENT, None, CLSCTX_ALL)?;
        let mut raw = std::ptr::null_mut();
        object.query(&INTERFACE, &mut raw).ok()?;
        let policy = IUnknown::from_raw(raw);
        let table = *(policy.as_raw() as *const *const *const core::ffi::c_void);
        let set: SetDefault = std::mem::transmute(*table.add(SET_DEFAULT_ENDPOINT));
        for role in 0..3 {
            set(policy.as_raw(), PCWSTR(id.as_ptr()), role).ok()?; // console, multimedia, calls
        }
    }
    Ok(())
}

/// Moves PC sound off the cable. Returns false if the cable was not the speaker.
pub fn restore(previous: &str) -> Result<bool> {
    let Some(cable) = devices::cable()? else {
        return Ok(false);
    };
    if !devices::is_default_output(&cable.playback) || previous == cable.playback {
        return Ok(false);
    }
    set_default_output(previous).map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sets the current speaker again, so nothing changes on the PC.
    #[test]
    #[ignore]
    fn windows_still_accepts_the_call() {
        let _com = crate::Com::new().unwrap();
        let current = devices::default_output().unwrap();
        set_default_output(&current).unwrap();
        assert_eq!(devices::default_output().unwrap(), current);
    }
}
