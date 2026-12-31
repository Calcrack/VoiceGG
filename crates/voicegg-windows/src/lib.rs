//! Everything that talks to Windows. Only documented APIs.
#![cfg(windows)]
pub mod cable_setup;
pub mod capture;
pub mod devices;
pub mod dialogs;
pub mod output_choice;
pub mod pipe;
pub mod render;
pub mod startup;
pub mod tray;
pub mod web;

pub use windows::core::{Error, HRESULT, Result};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// COM for the current thread, released on drop. Declare it before any COM object.
pub struct Com(());

impl Com {
    pub fn new() -> windows::core::Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self(()))
    }
}

/// True when the Windows display language is Spanish.
pub fn spanish() -> bool {
    const SPANISH: u16 = 0x0a;
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == SPANISH }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
