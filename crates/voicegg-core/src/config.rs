//! Persistent settings. A damaged file never stops the app: it is set aside and replaced.
use crate::model::fast_processor;
use crate::sound::Sound;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

pub const THEMES: [&str; 3] = ["system", "light", "dark"];
/// Models to clean with: the user's own Sonar file, or the included ones.
/// The last one is only offered where the others may be too heavy.
pub const CLEANERS: [&str; 5] = ["sonar", "medium-v9", "fast-m", "tono-9", "fast-s"];
pub const LANGUAGES: [&str; 3] = ["system", "es", "en"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Off until the user turns it on: the microphone is never opened by surprise.
    pub enabled: bool,
    /// Windows endpoint ID. `None` follows the default communications microphone.
    pub microphone: Option<String>,
    /// 0..=100. Zero is the explicit choice of the original voice.
    pub intensity: u8,
    pub suppression: bool,
    /// Touches after the model. All at rest until the user moves something.
    pub sound: Sound,
    /// The last adjustments that were not a profile, so that trying one never loses them.
    pub my_sound: Option<Sound>,
    /// One of `CLEANERS`. Never changed without the user asking.
    pub cleaner: String,
    /// Kept, so that closing and opening VoiceGG never puts a muted microphone back on air.
    pub muted: bool,
    /// Where the user hears themself: an endpoint ID, or `None` for the Windows output.
    pub monitor_output: Option<String>,
    /// 10..=100. Only for the user's own ears.
    pub monitor_volume: u8,
    /// Mutes from any program, as `Shortcut` writes it. Empty for none.
    pub mute_key: String,
    pub start_with_windows: bool,
    /// Off until the user agrees: asking for new versions contacts GitHub.
    pub check_updates: bool,
    /// "system", "es" or "en".
    pub language: String,
    /// "system", "light" or "dark".
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            microphone: None,
            intensity: 100,
            suppression: true,
            sound: Sound::default(),
            my_sound: None,
            cleaner: "fast-m".into(),
            muted: false,
            monitor_output: None,
            monitor_volume: 100,
            mute_key: "Ctrl+Alt+M".into(),
            start_with_windows: false,
            check_updates: false,
            language: "system".into(),
            theme: "system".into(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = fs::read(path) else {
            return Self::default();
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(mut s) => {
                s.intensity = s.intensity.min(100);
                s.monitor_volume = s.monitor_volume.clamp(10, 100);
                if s.cleaner == "fast-s" && fast_processor() {
                    s.cleaner = "fast-m".into(); // here M costs about the same
                }
                s.sound = s.sound.limited();
                s.my_sound = s.my_sound.map(Sound::limited);
                s.keep_my_sound();
                s
            }
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("damaged.json"));
                Self::default()
            }
        }
    }

    /// Writes beside the target and renames, so a power cut cannot truncate it.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
    }

    /// Called after every change of `sound`.
    pub fn keep_my_sound(&mut self) {
        if self.sound.profile_in_use().is_none() {
            self.my_sound = Some(self.sound);
        }
    }

    pub fn bypass(&self) -> bool {
        !self.suppression || self.intensity == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trying_a_profile_keeps_my_own_adjustments() {
        let mut s = Settings::default();
        s.keep_my_sound();
        assert_eq!(s.my_sound, None);
        let mine = Sound {
            body: 3,
            ..Default::default()
        };
        for sound in [mine, mine.profile(1), mine.profile(2), mine.profile(0)] {
            s.sound = sound;
            s.keep_my_sound();
            assert_eq!(s.my_sound, Some(mine));
        }
    }

    #[test]
    fn round_trip_and_damage_recovery() {
        let dir = std::env::temp_dir().join(format!("voicegg-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings {
            intensity: 42,
            microphone: Some("id".into()),
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        fs::write(
            &path,
            r#"{"intensity":250,"future_field":1,"cleaner":"fast-s"}"#,
        )
        .unwrap();
        assert_eq!(Settings::load(&path).intensity, 100);
        let light = if fast_processor() { "fast-m" } else { "fast-s" };
        assert_eq!(Settings::load(&path).cleaner, light);
        fs::write(&path, "{ broken").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        assert!(path.with_extension("damaged.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
