//! A key combination that works in every program, written the way people read it: "Ctrl+Alt+M".
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows virtual-key code.
    pub code: u16,
}

const NAMED: [(&str, u16); 6] = [
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
];
const F1: u16 = 0x70;

fn code(name: &str) -> Option<u16> {
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        // Windows keeps F12 for debuggers.
        return ((1..=24).contains(&n) && n != 12).then_some(F1 + n - 1);
    }
    if let [c @ (b'A'..=b'Z' | b'0'..=b'9')] = name.as_bytes() {
        return Some((*c).into());
    }
    NAMED.iter().find(|k| k.0 == name).map(|k| k.1)
}

impl Shortcut {
    /// `None` for keys that cannot be used, or that would get in the way of typing.
    pub fn new(ctrl: bool, alt: bool, shift: bool, key: &str) -> Option<Self> {
        let code = code(key)?;
        (ctrl || alt || code >= F1).then_some(Self {
            ctrl,
            alt,
            shift,
            code,
        })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = parts.pop()?;
        let mut held = [false; 3];
        for p in parts {
            held[["Ctrl", "Alt", "Shift"].iter().position(|m| *m == p)?] = true;
        }
        Self::new(held[0], held[1], held[2], key)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        match NAMED.iter().find(|k| k.1 == self.code) {
            Some(k) => f.write_str(k.0),
            None if self.code >= F1 => write!(f, "F{}", self.code - F1 + 1),
            None => write!(f, "{}", self.code as u8 as char),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_survive_being_written_and_read() {
        for text in [
            "Ctrl+Alt+M",
            "F8",
            "Shift+F24",
            "Alt+0",
            "Ctrl+Shift+PageUp",
        ] {
            assert_eq!(Shortcut::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Shortcut::parse("Ctrl+Alt+M").unwrap().code, 0x4D);
        // Alone these would stop the user from typing; the rest are not keys we know.
        for text in [
            "", "M", "Shift+M", "Insert", "F12", "F25", "Ctrl+", "Hyper+M", "Ctrl+Ñ",
        ] {
            assert_eq!(Shortcut::parse(text), None, "{text}");
        }
    }
}
