//! Media jobs run on a worker thread. Only status and cancellation are shared with the UI.
mod download;
mod filename;
mod media;
mod recognition;
mod runtime;
#[cfg(test)]
mod tests;
use anyhow::{ensure, Context, Result};
pub use download::{inspect, Info};
pub use filename::clean;
use media::convert;
use recognition::{speech, translate};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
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
    pub stop: Arc<AtomicBool>,
    pub progress_state: Arc<Mutex<(String, f32)>>,
}
impl State {
    pub fn set(&self, message: impl Into<String>, progress: f32) {
        *self.progress_state.lock().unwrap() = (message.into(), progress);
    }
    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Ordering::Relaxed), "Остановлено");
        Ok(())
    }
}
pub struct Task {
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
    let mut suffixes = task.formats.clone();
    if task.translate && task.lang == 2 && suffixes.iter().any(|suffix| suffix == "TXT") {
        suffixes.push("ru.txt".into())
    }
    let base = (1..)
        .map(|number| {
            if number == 1 {
                name.clone()
            } else {
                format!("{name} ({number})")
            }
        })
        .find(|stem| {
            suffixes.iter().all(|extension| {
                !task
                    .folder
                    .join(format!("{stem}.{}", extension.to_lowercase()))
                    .exists()
            })
        })
        .unwrap();
    let mut original = String::new();
    for format in suffixes {
        state.check()?;
        let extension = format.to_lowercase();
        let path = workspace.join(format!("result.{extension}"));
        if extension == "txt" {
            original = speech(inputs.last().unwrap(), workspace, &task, &state)?;
            fs::write(&path, format!("\u{feff}{original}"))?
        } else if extension == "ru.txt" {
            fs::write(&path, format!("\u{feff}{}", translate(&original, &state)?))?
        } else {
            state.set(format!("Сохранение · {format}"), -1.);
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
