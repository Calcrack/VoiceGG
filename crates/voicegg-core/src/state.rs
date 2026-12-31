//! Engine state is derived from facts, never set by hand, so the UI cannot drift from reality.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineState {
    Stopped,
    Initializing,
    Ready,
    Processing,
    Bypass,
    Muted,
    Reconnecting,
    ModelUnavailable,
    InferenceError,
    DeviceError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Closed,
    Opening,
    /// Open, but no audio has arrived yet.
    Open,
    Streaming,
    /// Lost; the engine is retrying.
    Lost,
    /// Gave up, or the user must act (for example, microphone access denied).
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Missing,
    Loaded,
    Failed,
}

#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub enabled: bool,
    pub muted: bool,
    /// The user explicitly asked for the original voice.
    pub bypass: bool,
    pub device: Device,
    pub model: Model,
}

/// What may leave the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Silence,
    Processed,
    Original,
}

impl Facts {
    pub fn state(&self) -> EngineState {
        use EngineState as S;
        if !self.enabled {
            return S::Stopped;
        }
        match self.device {
            Device::Closed | Device::Opening => return S::Initializing,
            Device::Lost => return S::Reconnecting,
            Device::Failed => return S::DeviceError,
            Device::Open | Device::Streaming => {}
        }
        if self.muted {
            return S::Muted;
        }
        if !self.bypass {
            match self.model {
                Model::Missing => return S::ModelUnavailable,
                Model::Failed => return S::InferenceError,
                Model::Loaded => {}
            }
        }
        match (self.device, self.bypass) {
            (Device::Open, _) => S::Ready,
            (_, true) => S::Bypass,
            (_, false) => S::Processing,
        }
    }
}

impl EngineState {
    /// Fail closed: the original voice leaves only in the state the user chose for it.
    pub fn output(self) -> Output {
        match self {
            Self::Processing => Output::Processed,
            Self::Bypass => Output::Original,
            _ => Output::Silence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_voice_only_leaves_when_explicitly_requested() {
        let devices = [
            Device::Closed,
            Device::Opening,
            Device::Open,
            Device::Streaming,
            Device::Lost,
            Device::Failed,
        ];
        for device in devices {
            for model in [Model::Missing, Model::Loaded, Model::Failed] {
                for bits in 0..8 {
                    let f = Facts {
                        enabled: bits & 1 != 0,
                        muted: bits & 2 != 0,
                        bypass: bits & 4 != 0,
                        device,
                        model,
                    };
                    let live = f.enabled && !f.muted && device == Device::Streaming;
                    let expected = match (live, f.bypass, model) {
                        (true, true, _) => Output::Original,
                        (true, false, Model::Loaded) => Output::Processed,
                        _ => Output::Silence,
                    };
                    assert_eq!(f.state().output(), expected, "{f:?}");
                }
            }
        }
    }
}
