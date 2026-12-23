pub mod audio;
pub mod capture;
pub mod gate;
pub mod issue;
pub mod language;
#[cfg(windows)]
#[path = "sapi.rs"]
mod local_voice;
#[cfg(target_os = "linux")]
#[path = "espeak.rs"]
mod local_voice;
pub mod memory;
pub mod pipeline;
#[cfg(target_os = "linux")]
mod pulse;
pub mod speech;
pub mod stt;
