
pub mod lang;
pub mod mix;
pub mod models;
pub mod summarize;
pub mod vad;

#[cfg(feature = "audio")]
pub mod audio;
#[cfg(feature = "audio")]
pub mod codec;

#[cfg(feature = "whisper")]
pub mod stt;

#[cfg(feature = "whisper")]
pub mod live;

pub const WHISPER_RATE: u32 = 16_000;
