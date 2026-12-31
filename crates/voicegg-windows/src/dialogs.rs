//! The standard Windows "Open file" window.
use std::path::PathBuf;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// Blocks until the user decides: call it from a background thread.
pub fn choose_dll(title: &str) -> Option<PathBuf> {
    let title = HSTRING::from(title);
    let mut path = vec![0u16; 4096];
    let owner = unsafe { FindWindowW(crate::tray::CLASS, w!("VoiceGG")) }.unwrap_or_default();
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: w!("Sonar.APO.dll\0*.dll\0"),
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut o) }.as_bool() {
        return None;
    }
    let end = path.iter().position(|&c| c == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&path[..end])))
}
