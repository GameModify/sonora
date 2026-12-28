use super::{
    bin, glossary_path,
    recognition::{render, Segment},
    runtime::{dict, runtime},
    State,
};
use anyhow::Result;
use pyo3::{
    prelude::*,
    types::{PyDict, PyString},
};
use regex::Regex;
use serde_json::json;
use std::fs;

fn sentences(segments: &[Segment]) -> Vec<Segment> {
    let mut groups = Vec::new();
    let mut current = Segment {
        start: 0,
        end: 0,
        text: String::new(),
    };
    for segment in segments {
        for word in segment.text.split_whitespace() {
            if !current.text.is_empty()
                && (segment.start > current.end + 1800 || current.text.len() + word.len() > 380)
            {
                groups.push(current);
                current = Segment {
                    start: 0,
                    end: 0,
                    text: String::new(),
                };
            }
            if current.text.is_empty() {
                current.start = segment.start;
            } else {
                current.text.push(' ');
            }
            current.end = segment.end;
            current.text.push_str(word);
            if word
                .trim_end_matches(['"', ')', '’', '”'])
                .ends_with(['.', '?', '!'])
                && !matches!(word, "Mr." | "Dr." | "Ms." | "Mrs." | "e.g." | "i.e.")
            {
                groups.push(current);
                current = Segment {
                    start: 0,
                    end: 0,
                    text: String::new(),
                };
            }
        }
    }
    if !current.text.is_empty() {
        groups.push(current);
    }
    groups
}
struct Glossary {
    pattern: Regex,
    entries: std::collections::HashMap<String, String>,
}
impl Glossary {
    fn new(source: &str) -> Result<Self> {
        let mut entries = std::collections::HashMap::new();
        for line in source
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (term, replacement) = line.split_once('=').unwrap_or((line, line));
            if !term.trim().is_empty() && !replacement.trim().is_empty() {
                entries.insert(term.trim().to_lowercase(), replacement.trim().to_owned());
            }
        }
        let mut terms: Vec<_> = entries.keys().map(|term| regex::escape(term)).collect();
        terms.sort_by_key(|term| std::cmp::Reverse(term.len()));
        let mut rules = Vec::new();
        if !terms.is_empty() {
            rules.push(format!("(?i:{})", terms.join("|")));
        }
        rules.push(r"[A-Z][A-Z0-9]{1,14}".into());
        rules.push(r"[A-Z][a-z]+(?:[A-Z][a-zA-Z]+)+".into());
        rules.push(r"[A-Z][a-z]{2,}(?: [A-Z][a-z]{2,}){1,2}".into());
        Ok(Self {
            pattern: Regex::new(&format!(r"\b(?:{})\b", rules.join("|")))?,
            entries,
        })
    }
    fn translate(
        &self,
        text: &str,
        mut infer: impl FnMut(&str) -> Result<String>,
    ) -> Result<String> {
        let mut protected = Vec::new();
        let mut masked = String::new();
        let mut start = 0;
        let mut number = 901000;
        for found in self.pattern.find_iter(text) {
            let term = found.as_str();
            let entry = self.entries.get(&term.to_lowercase());
            if entry.is_none()
                && matches!(
                    term.split_whitespace().next(),
                    Some(
                        "The"
                            | "And"
                            | "What"
                            | "This"
                            | "That"
                            | "You"
                            | "Did"
                            | "OK"
                            | "If"
                            | "One"
                            | "All"
                            | "How"
                            | "Will"
                            | "Can"
                            | "Yes"
                            | "No"
                    )
                )
            {
                continue;
            }
            while text.contains(&number.to_string()) {
                number += 1;
            }
            masked.push_str(&text[start..found.start()]);
            masked.push_str(&format!("[{number}]"));
            protected.push((
                found.range(),
                number.to_string(),
                entry.map(String::as_str).unwrap_or(term),
            ));
            number += 1;
            start = found.end();
        }
        masked.push_str(&text[start..]);
        let mut output = infer(&masked)?;
        if protected
            .iter()
            .all(|(_, key, _)| output.matches(key).count() == 1)
        {
            for (_, key, value) in protected {
                output = output
                    .replace(&format!("[{key}]"), value)
                    .replace(&key, value);
            }
            return Ok(output);
        }
        // If a marker was lost or repeated, preserve terms at their source boundaries.
        let mut restored = String::new();
        let mut offset = 0;
        for (range, _, term) in protected {
            restored.push_str(&infer_gap(&text[offset..range.start], &mut infer)?);
            restored.push_str(term);
            offset = range.end;
        }
        restored.push_str(&infer_gap(&text[offset..], &mut infer)?);
        Ok(restored)
    }
}
fn infer_gap(input: &str, infer: &mut impl FnMut(&str) -> Result<String>) -> Result<String> {
    if !input.chars().any(char::is_alphabetic) {
        return Ok(input.to_owned());
    }
    Ok(format!(
        "{}{}{}",
        if input.starts_with(' ') { " " } else { "" },
        infer(input.trim())?,
        if input.ends_with(' ') { " " } else { "" }
    ))
}

pub(super) fn translate(source: &[Segment], state: &State, timestamps: bool) -> Result<String> {
    let glossary = Glossary::new(&fs::read_to_string(glossary_path()).unwrap_or_default())?;
    let mut groups = sentences(source);
    let count = groups.len();
    state.set("Перевод на русский", 0.);
    Python::with_gil(|py| -> Result<String> {
        runtime(py)?;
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

        let infer = |line: &str| -> Result<String> {
            state.check()?;
            let tokens = tokenizer
                .call_method("encode", (line,), Some(&options))?
                .extract::<Vec<String>>()?;
            let mut pieces = Vec::new();
            for chunk in tokens.chunks(240) {
                let batch = translator.call_method1("translate_batch", (vec![chunk.to_vec()],))?;
                let words = batch.get_item(0)?.getattr("hypotheses")?.get_item(0)?;
                pieces.push(
                    tokenizer
                        .call_method1("decode", (words,))?
                        .extract::<String>()?,
                );
            }
            Ok(pieces.join(" "))
        };
        for (index, segment) in groups.iter_mut().enumerate() {
            segment.text = glossary.translate(&segment.text, infer)?;
            state.set(
                format!("Перевод на русский   {} / {count}", index + 1),
                (index + 1) as f32 / count as f32,
            );
        }
        Ok(render(&groups, timestamps))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joins_fragments_and_keeps_real_repetitions() {
        let input = ["I have been working", "for half my life. Go!", "Go!"]
            .into_iter()
            .enumerate()
            .map(|(index, text)| Segment {
                start: index as u64 * 1000,
                end: index as u64 * 1000 + 950,
                text: text.into(),
            })
            .collect::<Vec<_>>();
        let output = sentences(&input);
        assert_eq!(output.len(), 3);
        assert_eq!(output[0].text, "I have been working for half my life.");
        assert_eq!(output[2].start, 2000);
        assert!(render(&output, true).contains("[00:00:02] Go!"));
    }
    #[test]
    fn protects_phrases_when_translation_drops_markers() -> Result<()> {
        let glossary = Glossary::new("Ocean Blue=Ocean Blue\nSDK")?;
        assert_eq!(
            glossary.translate("ocean blue SDK!", |_| Ok(String::new()))?,
            "Ocean Blue SDK!"
        );
        assert_eq!(
            glossary.translate(
                "Ocean Blue and SDK",
                |line| Ok(line.replace(" and ", " и "))
            )?,
            "Ocean Blue и SDK"
        );
        Ok(())
    }
}
