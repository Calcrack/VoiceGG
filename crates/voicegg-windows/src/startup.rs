//! Start with Windows, through the per-user Run key. No administrator rights, no services.
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, Result};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Settings record that the user switched an entry off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn read(key: &str, name: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut size = 0u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            kind,
            None,
            None,
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let mut data = vec![0u8; size as usize];
        let into = data.as_mut_ptr().cast();
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            kind,
            None,
            Some(into),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        data.truncate(size as usize);
        Some(data)
    }
}

/// The registered command, if there is one.
pub fn command(name: &str) -> Option<String> {
    let bytes = read(RUN, name, RRF_RT_REG_SZ)?;
    let wide: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    Some(
        String::from_utf16_lossy(&wide)
            .trim_end_matches('\0')
            .to_owned(),
    )
}

/// True if Windows will really start it, taking Task Manager's switch into account.
pub fn enabled(name: &str) -> bool {
    let off = read(APPROVED, name, RRF_RT_REG_BINARY)
        .is_some_and(|b| b.first().is_some_and(|f| f & 1 == 1));
    command(name).is_some() && !off
}

/// `None` removes the entry.
pub fn set(name: &str, command: Option<&str>) -> Result<()> {
    let (run, approved, value) = (
        HSTRING::from(RUN),
        HSTRING::from(APPROVED),
        HSTRING::from(name),
    );
    unsafe {
        // Forget an earlier "off" in Task Manager: the user has just decided again.
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &approved, &value);
        match command {
            Some(c) => {
                let wide: Vec<u16> = c.encode_utf16().chain([0]).collect();
                let size = (wide.len() * 2) as u32;
                let data = Some(wide.as_ptr().cast());
                RegSetKeyValueW(HKEY_CURRENT_USER, &run, &value, REG_SZ.0, data, size).ok()
            }
            None if self::command(name).is_none() => Ok(()),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, &run, &value).ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses its own entry, removed at the end.
    #[test]
    fn entry_can_be_added_and_removed() {
        let name = format!("VoiceGG-test-{}", std::process::id());
        assert!(!enabled(&name));
        set(&name, Some(r#""C:\a folder\VoiceGG.exe" --background"#)).unwrap();
        let (on, text) = (enabled(&name), command(&name));
        set(&name, None).unwrap();
        assert!(on);
        assert_eq!(
            text.as_deref(),
            Some(r#""C:\a folder\VoiceGG.exe" --background"#)
        );
        assert!(!enabled(&name));
        set(&name, None).unwrap(); // removing twice is fine
    }
}
