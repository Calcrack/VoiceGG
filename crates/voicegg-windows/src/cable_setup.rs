//! Installs VB-CABLE from its official site, at the user's request. VoiceGG does not bundle it.
use crate::web::{curl, system_tool};
use crate::{Com, devices, output_choice};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use std::{fs, thread};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::core::{HSTRING, PCWSTR, w};

pub const LICENSE_URL: &str = "https://vb-audio.com/Services/licensing.htm";
/// Where VB-CABLE comes from and where its users can donate. Its licence asks to show it.
pub const ORIGIN_URL: &str = "https://www.vb-cable.com";
const URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
/// The exact package that was reviewed. Anything else is refused before it can run.
const SHA256: &str = "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Downloading,
    Installing,
    Checking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ready,
    /// Installed, but Windows shows the device only after a restart.
    RestartNeeded,
    /// The user declined the administrator prompt.
    Cancelled,
    Failed(String),
}

/// Blocks until finished: call it from a background thread.
pub fn install(mut on_step: impl FnMut(Step)) -> Outcome {
    let dir = std::env::temp_dir().join(format!("VoiceGG-cable-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let speaker = Com::new()
        .ok()
        .and_then(|_com| devices::default_output().ok());
    on_step(Step::Downloading);
    let outcome = match fetch(&dir) {
        Err(e) => Outcome::Failed(e),
        Ok(setup) => {
            on_step(Step::Installing);
            match run_elevated(&setup) {
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Outcome::Cancelled,
                Err(e) => Outcome::Failed(e.message()),
                Ok(()) => {
                    on_step(Step::Checking);
                    if appears(speaker.as_deref()) {
                        Outcome::Ready
                    } else {
                        Outcome::RestartNeeded
                    }
                }
            }
        }
    };
    let _ = fs::remove_dir_all(&dir);
    outcome
}

fn fetch(dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = dir.join("cable.zip");
    let ok = |c: &mut Command| c.status().is_ok_and(|s| s.success());
    if !ok(curl(URL, 180).arg("--output").arg(&zip)) {
        return Err("Download failed. Check your internet connection".into());
    }
    let bytes = fs::read(&zip).map_err(|e| e.to_string())?;
    if sha256(&bytes)? != SHA256 {
        return Err("The downloaded file is not the expected one, so it was not run".into());
    }
    if !ok(system_tool("tar.exe")
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(dir))
    {
        return Err("Could not unpack the download".into());
    }
    let setup = dir.join("VBCABLE_Setup_x64.exe");
    if setup.is_file() {
        Ok(setup)
    } else {
        Err("Installer missing from the download".into())
    }
}

fn sha256(data: &[u8]) -> Result<String, String> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }
        .ok()
        .map_err(|e| e.message())?;
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

fn run_elevated(setup: &Path) -> windows::core::Result<()> {
    let file = HSTRING::from(setup.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: w!("-i -h"),
        nShow: 1,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info)?;
        if !info.hProcess.is_invalid() {
            WaitForSingleObject(info.hProcess, INFINITE);
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

/// Waits for the cable and gives PC sound back to the speaker that was in use: Windows tends to
/// move it to the new device, and then everyone in the call hears it.
fn appears(speaker: Option<&str>) -> bool {
    let Ok(_com) = Com::new() else { return false };
    let found = (0..15).any(|_| {
        thread::sleep(Duration::from_secs(1));
        matches!(devices::cable(), Ok(Some(_)))
    });
    if found {
        let _ = devices::name_cable(); // only a convenience: any name works
    }
    if let (true, Some(id)) = (found, speaker) {
        for _ in 0..5 {
            let _ = output_choice::restore(id);
            thread::sleep(Duration::from_secs(1));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_the_published_test_vector() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc").unwrap(), abc);
    }

    /// Needs internet: cargo test -p voicegg-windows -- --ignored
    #[test]
    #[ignore]
    fn official_package_is_still_the_reviewed_one() {
        let dir = std::env::temp_dir().join("VoiceGG-cable-test");
        assert!(fetch(&dir).unwrap().is_file());
        fs::remove_dir_all(dir).unwrap();
    }
}
