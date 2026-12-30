//! Export one local file or a selection of remote tracks to the requested formats.
use super::{
    available_stem, clean, download, extensions, media::convert, recognition,
    translation::translate, Info, SpeechOptions, State, LANG, MODELS,
};
use anyhow::{ensure, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub enum Source<'a> {
    Local(&'a Path),
    Remote {
        info: &'a Info,
        parts: &'a [usize],
        proxy: &'a str,
    },
}
#[derive(Clone)]
pub struct ExportOptions {
    pub speech: SpeechOptions,
    pub folder: PathBuf,
    pub name: String,
    pub formats: Vec<String>,
    pub lang: usize,
    pub model: usize,
    pub translate: bool,
}
pub fn export(source: Source<'_>, task: &ExportOptions, state: &State) -> Result<Vec<PathBuf>> {
    fs::create_dir_all(&task.folder)?;
    ensure!(
        task.model < MODELS.len() && task.lang < LANG.len(),
        "Проверьте параметры распознавания"
    );
    ensure!(!task.formats.is_empty(), "Выберите формат");
    let temporary = tempfile::tempdir_in(&task.folder)?;
    let workspace = temporary.path();
    let (inputs, codec) = match source {
        Source::Local(path) => (vec![path.to_owned()], String::new()),
        Source::Remote { info, parts, proxy } => {
            download::download_tracks(info, parts, proxy, workspace, state)?
        }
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
            original = recognition::speech(inputs.last().unwrap(), workspace, task, state)?;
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
                    translate(&original, state, task.speech.timestamps)?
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
                state,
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
