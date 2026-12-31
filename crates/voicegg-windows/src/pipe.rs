//! Local named pipe. Remote clients are rejected, and the default security descriptor only
//! lets the same user, administrators and the system send commands.
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::FromRawHandle;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::core::HSTRING;

/// One engine per Windows session. `suffix` isolates tests from the real engine.
pub fn name(suffix: &str) -> String {
    let mut session = 0;
    let _ = unsafe { ProcessIdToSessionId(std::process::id(), &mut session) };
    format!(r"\\.\pipe\VoiceGG-engine-{session}{suffix}")
}

pub struct Server {
    name: HSTRING,
    next: Option<File>,
}

impl Server {
    /// Fails if another engine already owns the name, which makes this the single-instance lock.
    pub fn bind(name: &str) -> io::Result<Self> {
        let name = HSTRING::from(name);
        let next = Some(instance(&name, true)?);
        Ok(Self { name, next })
    }

    /// Waits for a client.
    pub fn accept(&mut self) -> io::Result<File> {
        use std::os::windows::io::AsRawHandle;
        let pipe = match self.next.take() {
            Some(p) => p,
            None => instance(&self.name, false)?,
        };
        let handle = windows::Win32::Foundation::HANDLE(pipe.as_raw_handle());
        if let Err(e) = unsafe { ConnectNamedPipe(handle, None) }
            && e.code() != ERROR_PIPE_CONNECTED.to_hresult()
        {
            return Err(e.into());
        }
        // Keep an instance alive at all times so nobody else can claim the name.
        self.next = Some(instance(&self.name, false)?);
        Ok(pipe)
    }
}

fn instance(name: &HSTRING, first: bool) -> io::Result<File> {
    let mut mode = PIPE_ACCESS_DUPLEX;
    if first {
        mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let handle = unsafe {
        CreateNamedPipeW(
            name,
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            65_536,
            65_536,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: we own this fresh handle and hand it over exactly once.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

pub fn connect(name: &str) -> io::Result<File> {
    for _ in 0..20 {
        match OpenOptions::new().read(true).write(true).open(name) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => {
                std::thread::sleep(Duration::from_millis(25));
            }
            other => return other,
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}
