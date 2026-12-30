//! Media jobs run on a worker thread. Only status and cancellation are shared with the UI.
mod download;
mod export;
mod filename;
mod lookup;
mod media;
mod playlist;
mod recognition;
mod runtime;
#[cfg(test)]
mod tests;
mod tracks;
mod translation;

use anyhow::{ensure, Result};
pub use download::{check_proxy, cover, inspect, Info};
pub use export::{export, ExportOptions, Source};
pub use filename::{available_stem, clean, extensions};
pub use lookup::worker;
pub use playlist::{batch, list, playlist_link, BatchResult, Episode, Playlist};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
pub use tracks::preferred_video;
fn home() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
fn bin() -> PathBuf {
    #[cfg(test)]
    if let Some(directory) = std::env::var_os("SONORA_TEST_BIN") {
        return directory.into();
    }
    home().join("bin")
}
pub const AUDIO: [&str; 5] = ["M4A", "MP3", "Opus", "WAV", "FLAC"];
pub const LANG: [&str; 4] = ["Авто", "Русский", "Английский", "Украинский"];
pub const MODELS: [&str; 3] = ["Tiny", "Base", "Small"];
pub const VIDEO: [&str; 2] = ["MP4", "MKV"];
#[derive(Default, Clone)]
pub struct State {
    prefix: String,
    pub report: Option<Arc<dyn Fn(f32) + Send + Sync>>,
    pub stop: Arc<AtomicBool>,
    pub progress_state: Arc<Mutex<(String, f32)>>,
}
impl State {
    pub fn set(&self, message: impl Into<String>, progress: f32) {
        if let Some(report) = &self.report {
            report(progress);
        }
        *self.progress_state.lock().unwrap() =
            (format!("{}{}", self.prefix, message.into()), progress);
    }
    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Ordering::Relaxed), "Остановлено");
        Ok(())
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Auto,
    Cpu,
    Gpu,
}
impl Device {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Авто",
            Self::Cpu => "CPU",
            Self::Gpu => "GPU",
        }
    }
}
#[derive(Default, Clone, Copy)]
pub struct SpeechOptions {
    pub device: Device,
    pub timestamps: bool,
    pub quality: bool,
}
pub fn glossary_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(home)
        .join("Sonora")
        .join("glossary.txt")
}
