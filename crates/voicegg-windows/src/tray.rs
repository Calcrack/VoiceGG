//! Notification area icon and its menu. Owns the message loop of the calling thread.
use voicegg_core::shortcut::Shortcut;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// Sent by the shell to our window, then re-posted so the loop can handle it.
const FROM_SHELL: u32 = WM_APP + 1;
const CLICK: u32 = WM_APP + 2;
const RESUMED: u32 = WM_APP + 3;
const ICON: u32 = 1;
/// The class winit gives its windows: a folder called VoiceGG has the same title in Explorer.
pub const CLASS: PCWSTR = w!("Window Class");
const TICK_MS: u32 = 250;

pub struct Item {
    pub text: &'static str,
    pub command: u32,
}

#[derive(PartialEq, Clone)]
pub struct Look {
    /// 32x32 straight-alpha RGBA.
    pub rgba: Vec<u8>,
    pub tip: String,
}

pub trait Handler {
    fn look(&self) -> Look;
    /// The first entry also runs on a left click. `None` draws a separator.
    fn menu(&self) -> Vec<Option<Item>>;
    fn command(&mut self, command: u32);
    /// The PC woke up: audio devices may be gone or different.
    fn resumed(&mut self);
    /// The combination to listen for in every program, if any.
    fn shortcut(&self) -> Option<Shortcut>;
    /// Whether Windows refused it because another program has it.
    fn shortcut_taken(&mut self, taken: bool);
    fn shortcut_pressed(&mut self);
    /// Runs about four times per second. Returns false to end the loop.
    fn tick(&mut self) -> bool;
}

extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == FROM_SHELL {
            let _ = PostMessageW(Some(h), CLICK, wp, lp);
            return LRESULT(0);
        }
        if msg == WM_POWERBROADCAST && wp.0 as u32 == PBT_APMRESUMEAUTOMATIC {
            let _ = PostMessageW(Some(h), RESUMED, WPARAM(0), LPARAM(0));
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

struct Icon {
    data: NOTIFYICONDATAW,
    look: Option<Look>,
    shown: bool,
}

impl Icon {
    fn update(&mut self, look: Look) {
        if self.shown && self.look.as_ref() == Some(&look) {
            return;
        }
        let old = self.data.hIcon;
        if let Some(icon) = make_icon(&look.rgba) {
            self.data.hIcon = icon;
        }
        self.data.szTip = [0; 128];
        for (to, from) in self.data.szTip[..127]
            .iter_mut()
            .zip(look.tip.encode_utf16())
        {
            *to = from;
        }
        unsafe {
            // Adding fails while the taskbar is not ready; the next tick tries again.
            let action = if self.shown { NIM_MODIFY } else { NIM_ADD };
            self.shown = Shell_NotifyIconW(action, &self.data).as_bool();
            if !old.is_invalid() && old != self.data.hIcon {
                let _ = DestroyIcon(old);
            }
        }
        self.look = Some(look);
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            let _ = DestroyIcon(self.data.hIcon);
        }
    }
}

/// Keeps Windows listening for the combination the user has chosen now.
struct Listening {
    window: HWND,
    now: Option<Shortcut>,
    taken: bool,
}

impl Listening {
    /// `again` retries a refused one: the other program may have closed.
    fn follow(&mut self, handler: &mut impl Handler, again: bool) {
        let wanted = handler.shortcut();
        if wanted == self.now && !(self.taken && again) {
            return;
        }
        self.stop();
        self.now = wanted;
        self.taken = wanted.is_some_and(|s| {
            let mut held = MOD_NOREPEAT;
            for (on, key) in [
                (s.ctrl, MOD_CONTROL),
                (s.alt, MOD_ALT),
                (s.shift, MOD_SHIFT),
            ] {
                if on {
                    held |= key;
                }
            }
            unsafe { RegisterHotKey(Some(self.window), 1, held, s.code.into()) }.is_err()
        });
        handler.shortcut_taken(self.taken);
    }

    fn stop(&mut self) {
        if self.now.take().is_some() && !self.taken {
            let _ = unsafe { UnregisterHotKey(Some(self.window), 1) };
        }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop();
    }
}

fn make_icon(rgba: &[u8]) -> Option<HICON> {
    let bgra: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect();
    if bgra.len() != 32 * 32 * 4 {
        return None;
    }
    let mask = [0u8; 32 * 32 / 8]; // unused: the alpha channel decides
    unsafe { CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), bgra.as_ptr()) }.ok()
}

pub fn run(handler: &mut impl Handler) -> Result<()> {
    let class = w!("VoiceGGTray");
    let window = unsafe {
        let c = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&c);
        let (ex, style) = (WINDOW_EX_STYLE(0), WS_OVERLAPPED);
        // A hidden top-level window: message-only windows do not hear the taskbar restart.
        CreateWindowExW(
            ex,
            class,
            w!("VoiceGG tray"),
            style,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?
    };
    let mut icon = Icon {
        data: NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: ICON,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: FROM_SHELL,
            ..Default::default()
        },
        look: None,
        shown: false,
    };
    icon.update(handler.look());
    let mut keys = Listening {
        window,
        now: None,
        taken: false,
    };
    unsafe { SetTimer(Some(window), 1, TICK_MS, None) };
    let mut msg = MSG::default();
    let mut ticks = 0u32;
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        match msg.message {
            WM_TIMER => {
                if !handler.tick() {
                    break;
                }
                ticks += 1;
                keys.follow(handler, ticks.is_multiple_of(20));
                // Explorer forgets every icon when it restarts, so check now and then.
                if ticks.is_multiple_of(20) && icon.shown {
                    icon.shown = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon.data) }.as_bool();
                }
                icon.update(handler.look());
            }
            RESUMED => handler.resumed(),
            WM_HOTKEY => {
                handler.shortcut_pressed();
                icon.update(handler.look());
            }
            CLICK => {
                let command = match msg.lParam.0 as u32 {
                    WM_LBUTTONUP => handler
                        .menu()
                        .into_iter()
                        .flatten()
                        .next()
                        .map(|i| i.command),
                    WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(window, &handler.menu())?,
                    _ => None,
                };
                if let Some(c) = command {
                    handler.command(c);
                    if !handler.tick() {
                        break;
                    }
                    icon.update(handler.look());
                }
            }
            _ => unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
    Ok(())
}

fn show_menu(window: HWND, items: &[Option<Item>]) -> Result<Option<u32>> {
    unsafe {
        let menu = CreatePopupMenu()?;
        for item in items {
            match item {
                Some(i) => {
                    let text = HSTRING::from(i.text);
                    AppendMenuW(menu, MF_STRING, i.command as usize, PCWSTR(text.as_ptr()))?;
                }
                None => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?,
            }
        }
        let mut at = POINT::default();
        GetCursorPos(&mut at)?;
        // Required so the menu closes when the user clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, None, window, None).0;
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        DestroyMenu(menu)?;
        Ok((chosen > 0).then_some(chosen as u32))
    }
}

/// Brings an already open window to the front. False if there is none.
pub fn focus(title: &str) -> bool {
    let title = HSTRING::from(title);
    unsafe {
        let Ok(h) = FindWindowW(CLASS, PCWSTR(title.as_ptr())) else {
            return false;
        };
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
        true
    }
}

/// Asks an open window to close, as its X button does.
pub fn close(title: &str) {
    let title = HSTRING::from(title);
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, PCWSTR(title.as_ptr())) {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}
