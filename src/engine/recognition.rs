use super::{
    bin,
    media::convert,
    runtime::{dict, runtime},
    State, Task, MODELS,
};
use anyhow::{ensure, Result};
use pyo3::{
    prelude::*,
    types::{PyBytes, PyDict, PyString},
};
use serde_json::json;
use std::{fs, io::Read, path::Path};
pub(super) fn speech(
    source: &Path,
    workspace: &Path,
    task: &Task,
    state: &State,
) -> Result<String> {
    let pcm = workspace.join("voice.pcm");
    state.set("Подготовка звука", -1.);
    convert(&[source.to_owned()], &pcm, "", state)?;
    Python::with_gil(|py| -> Result<_> {
        runtime(py)?;
        let numpy = py.import("numpy")?;
        let model = MODELS[task.model];
        let options = dict(
            py,
            json!({"n_threads":6,"print_progress":false,"print_realtime":false,"translate":false,"language":(["auto","ru","en","uk"][task.lang])}),
        )?;
        let whisper = py.import("pywhispercpp.model")?.getattr("Model")?.call(
            (bin().join(format!("ggml-{}.bin", model.to_lowercase())),),
            Some(&options),
        )?;
        let mut audio_file = fs::File::open(pcm)?;
        let total = audio_file.metadata()?.len();
        let mut position = 0;
        let mut result = String::new();
        while position < total {
            state.check()?;
            state.set(
                format!("Распознавание · {model}"),
                position as f32 / total as f32,
            );
            let mut buffer = vec![0; ((total - position).min(32000 * 60)) as usize];
            audio_file.read_exact(&mut buffer)?;
            position += buffer.len() as u64;
            let samples = numpy
                .call_method1("frombuffer", (PyBytes::new(py, &buffer), "<i2"))?
                .call_method1("astype", ("float32",))?
                .call_method1("__truediv__", (32768.0,))?;
            for segment in whisper.call_method1("transcribe", (samples,))?.try_iter()? {
                let line_text = segment?.getattr("text")?.extract::<String>()?;
                if !line_text.trim().is_empty() {
                    result.push_str(line_text.trim());
                    result.push('\n');
                }
            }
        }
        ensure!(!result.is_empty(), "Не удалось распознать речь");
        Ok(result)
    })
}
pub(super) fn translate(source: &str, state: &State) -> Result<String> {
    Python::with_gil(|py| -> Result<_> {
        let model_directory = bin().join("translate-en_ru-1_9");
        let tokenizer = py
            .import("sentencepiece")?
            .getattr("SentencePieceProcessor")?
            .call(
                (),
                Some(&dict(
                    py,
                    json!({"model_file":model_directory.join("sentencepiece.model")}),
                )?),
            )?;
        let translator = py.import("ctranslate2")?.getattr("Translator")?.call(
            (model_directory.join("model").to_string_lossy().to_string(),),
            Some(&dict(
                py,
                json!({"device":"cpu","compute_type":"int8","intra_threads":4}),
            )?),
        )?;
        let options = PyDict::new(py);
        options.set_item("out_type", py.get_type::<PyString>())?;
        let mut translated = String::new();
        let count = source.lines().count();
        for (index, line) in source.lines().enumerate() {
            state.check()?;
            state.set("Перевод на русский", index as f32 / count as f32);
            let tokens = tokenizer
                .call_method("encode", (line,), Some(&options))?
                .extract::<Vec<String>>()?;
            for chunk in tokens.chunks(180) {
                let batch = translator.call_method1("translate_batch", (vec![chunk.to_vec()],))?;
                let words = batch.get_item(0)?.getattr("hypotheses")?.get_item(0)?;
                translated.push_str(
                    &tokenizer
                        .call_method1("decode", (words,))?
                        .extract::<String>()?,
                );
                translated.push('\n');
            }
        }
        Ok(translated)
    })
}
