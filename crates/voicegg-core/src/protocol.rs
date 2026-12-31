//! Messages between the engine and its interface: one JSON object per line.
use crate::config::Settings;
use crate::sound::Sound;
use crate::state::EngineState;
use crate::timing::Spread;
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
pub const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "value", rename_all = "snake_case")]
pub enum Request {
    Status,
    /// How long each part has taken since the microphone was opened.
    Timing,
    Devices,
    SetEnabled(bool),
    SetMuted(bool),
    SetSuppression(bool),
    SetIntensity(u8),
    /// All the finishing touches at once.
    SetSound(Sound),
    /// Gives the cable VoiceGG's name in Windows.
    NameCable,
    /// `null` follows the Windows default communications microphone.
    SetMicrophone(Option<String>),
    /// One of `config::THEMES`.
    SetTheme(String),
    /// One of `config::LANGUAGES`.
    SetLanguage(String),
    RestartEngine,
    SetStartWithWindows(bool),
    /// As `Shortcut` writes it, or empty for none.
    SetMuteKey(String),
    SetCheckUpdates(bool),
    /// One of `config::CLEANERS`.
    SetCleaner(String),
    /// A file chosen by the user, or `null` to look for SteelSeries GG on this PC.
    ImportModel(Option<String>),
    /// Plays on the Windows output what other people are hearing.
    SetListening(bool),
    /// Endpoint ID, or `null` for the Windows output.
    SetMonitorOutput(Option<String>),
    /// 10..=100.
    SetMonitorVolume(u8),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Microphone {
    pub id: String,
    pub name: String,
    pub default: bool,
    /// Software device: a possible feedback path, not a physical microphone.
    pub is_virtual: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub version: u32,
    pub state: EngineState,
    pub muted: bool,
    /// Another program already has that combination.
    pub mute_key_taken: bool,
    pub settings: Settings,
    /// Name of the microphone in use, if one is open.
    pub microphone: Option<String>,
    pub model: Option<String>,
    pub model_test_only: bool,
    /// Loading was tried and failed; `None` in `model` alone means it is still loading.
    pub model_missing: bool,
    /// `None` until a virtual microphone driver exists and is connected.
    pub virtual_microphone: Option<String>,
    /// Name of the installed cable, even while the engine is off.
    pub cable: Option<String>,
    /// Windows is playing its own sound into the cable, so others would hear it.
    pub cable_is_speaker: bool,
    /// The cable refused exclusive mode, so screen sharing could pick up the voice.
    pub cable_shared: bool,
    /// Windows already offers the cable to every program as the default microphone.
    pub cable_is_microphone: bool,
    /// The user is hearing themself right now.
    pub listening: bool,
    /// It was asked for and could not start, or the output went away.
    pub listening_failed: bool,
    /// Grows each time the tray asks for the settings page.
    pub settings_requests: u32,
    /// Peak levels of the last block, 0..=1, measured on real audio.
    pub level_in: f32,
    pub level_out: f32,
    /// The microphone reached full scale in the last two seconds: it arrives distorted.
    pub clipped: bool,
    pub process_ms: f32,
    /// Part of the whole processor that the model alone is using, in percent.
    pub model_cpu: f32,
    pub discontinuities: u64,
    pub output_glitches: u64,
    /// Delay kept before the cable. It grows when the PC delivers audio late.
    pub cushion_ms: u32,
    /// Measured: from when Windows received the sound until it is handed to the cable.
    pub delay_ms: u32,
    pub dropped_samples: u64,
    pub last_error: Option<String>,
}

/// In milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    /// From when Windows received a microphone block until VoiceGG starts on it.
    pub capture: Spread,
    /// Everything done with that block.
    pub work: Spread,
    /// Audio held before the cable.
    pub cushion: Spread,
    /// Total: how old the voice is when it is handed to the cable.
    pub total: Spread,
    /// Part of the total that belongs to the model: its block and what it looks back.
    pub model: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Response {
    Status(Box<Status>),
    Timing(Box<Timing>),
    Devices(Vec<Microphone>),
    Ok,
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_stable() {
        let s = serde_json::to_string(&Request::SetIntensity(80)).unwrap();
        assert_eq!(s, r#"{"cmd":"set_intensity","value":80}"#);
        assert_eq!(
            serde_json::from_str::<Request>(r#"{"cmd":"status"}"#).unwrap(),
            Request::Status
        );
        assert!(serde_json::from_str::<Request>(r#"{"cmd":"format_disk"}"#).is_err());
    }
}
