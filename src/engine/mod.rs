//! Media jobs run on a worker thread. Only status and cancellation are shared with the UI.
mod download;
mod filename;
mod lookup;
mod media;
mod playlist;
pub use lookup::worker;
pub use playlist::{batch, list, playlist_link, BatchResult, Episode, Playlist};
mod recognition;
mod runtime;
#[cfg(test)]
mod tests;
mod translation;
use anyhow::{ensure, Context, Result};
pub use download::{check_proxy, cover, inspect, Info};
pub use filename::{available_stem, clean, extensions};
use media::convert;
use recognition::speech;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use translation::translate;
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
#[derive(Clone)]
pub struct Task {
    pub speech: SpeechOptions,
    pub info: Option<Arc<Info>>,
    pub parts: Vec<usize>,
    pub local: Option<PathBuf>,
    pub folder: PathBuf,
    pub name: String,
    pub formats: Vec<String>,
    pub lang: usize,
    pub model: usize,
    pub translate: bool,
    pub proxy: String,
}
pub fn export(task: Task, state: State) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(&task.folder)?;
    ensure!(
        task.model < MODELS.len() && task.lang < LANG.len(),
        "Проверьте параметры распознавания"
    );
    ensure!(!task.formats.is_empty(), "Выберите формат");
    let temporary = tempfile::tempdir_in(&task.folder)?;
    let workspace = temporary.path();
    let (inputs, codec) = if let Some(source) = &task.local {
        (vec![source.clone()], String::new())
    } else {
        let media = task.info.as_ref().context("Получите список форматов")?;
        download::download_tracks(media, &task.parts, &task.proxy, workspace, &state)?
    };
    ensure!(!inputs.is_empty(), "Нет доступной дорожки");
    let name = clean(&task.name);
    let mut results = vec![];
    let suffixes = extensions(&task.formats, task.translate && task.lang == 2);
    let base = available_stem(&task.folder, &name, &suffixes);
    let mut original = Vec::new();
    for extension in suffixes {
        state.check()?;
        let path = workspace.join(format!("result.{extension}"));
        if extension == "txt" {
            original = speech(inputs.last().unwrap(), workspace, &task, &state)?;
            fs::write(
                &path,
                format!(
                    "\u{feff}{}",
                    recognition::render(&original, task.speech.timestamps)
                ),
            )?
        } else if extension == "ru.txt" {
            fs::write(
                &path,
                format!(
                    "\u{feff}{}",
                    translate(&original, &state, task.speech.timestamps)?
                ),
            )?
        } else {
            state.set(format!("Сохранение {}", extension.to_uppercase()), -1.);
            convert(
                if matches!(extension.as_str(), "mp4" | "mkv") {
                    &inputs
                } else {
                    &inputs[inputs.len() - 1..]
                },
                &path,
                &codec,
                &state,
            )?;
        }
        state.check()?;
        let destination = task.folder.join(format!("{base}.{extension}"));
        ensure!(!destination.exists(), "Файл уже существует");
        fs::rename(path, &destination)?;
        results.push(destination);
    }
    Ok(results)
}
