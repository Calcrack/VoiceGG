//! Portable heart of VoiceGG: no Windows calls, no I/O on the audio path.
pub mod config;
pub mod drift;
pub mod icon;
pub mod level;
pub mod model;
pub mod pipeline;
pub mod protocol;
pub mod relay;
pub mod shortcut;
pub mod sound;
pub mod state;
pub mod timing;

/// Internal processing rate, mono f32.
pub const SAMPLE_RATE: u32 = 48_000;
