//! Small downloads with the curl and tar that ship with Windows 10 and 11.
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

pub(crate) fn system_tool(name: &str) -> Command {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    let mut c = Command::new(root.join("System32").join(name));
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// HTTPS only, silent, and it always ends.
pub(crate) fn curl(url: &str, seconds: u32) -> Command {
    let mut c = system_tool("curl.exe");
    c.args(["--disable", "--fail", "--silent", "--proto", "=https"])
        .args(["--connect-timeout", "15", "--max-time"])
        .arg(seconds.to_string())
        .arg(url);
    c
}

/// Reads a short text. Nothing about the user or the PC is added to the request.
pub fn text(url: &str) -> Option<String> {
    const LIMIT: &str = "1000000";
    let out = curl(url, 20)
        .args(["--max-filesize", LIMIT])
        .output()
        .ok()?;
    out.status.success().then_some(())?;
    String::from_utf8(out.stdout).ok()
}
