use super::{bin, media::convert, Device, ExportOptions, State, MODELS};
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug)]
pub(super) struct Segment {
    pub start: u64,
    pub end: u64,
    pub text: String,
}
pub(super) fn clock(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}
pub(super) fn render(items: &[Segment], timestamps: bool) -> String {
    let mut output = String::new();
    for item in items {
        if timestamps {
            output.push_str(&format!("[{}] ", clock(item.start / 1000)));
        }
        output.push_str(&item.text);
        output.push('\n');
    }
    output
}

pub(super) fn speech(
    source: &Path,
    workspace: &Path,
    task: &ExportOptions,
    state: &State,
) -> Result<Vec<Segment>> {
    let wave = workspace.join("voice.wav");
    state.set("Подготовка звука", -1.);
    convert(&[source.to_owned()], &wave, "speech", state)?;
    let duration = fs::metadata(&wave)?.len().saturating_sub(44) / 32;
    let seconds = duration / 1000;
    let use_gpu =
        task.speech.device != Device::Cpu && bin().join("whisper/ggml-cuda.dll").is_file();
    let mut gpu = use_gpu;
    let mut segments = match run(workspace, task, state, seconds, gpu, None) {
        Err(_) if use_gpu => {
            state.check()?;
            state.set("GPU недоступен. Повтор на CPU", -1.);
            gpu = false;
            run(workspace, task, state, seconds, false, None)
        }
        result => result,
    }?;
    let mut retries = Vec::new();
    let mut previous = 0;
    for segment in &segments {
        if segment.start >= previous + 7000 {
            retries.push((previous, segment.start.min(previous + 25000)));
        }
        let words = segment.text.split_whitespace().count() as u64;
        if segment.end >= segment.start + 12000 && words <= 5 && segment.text.chars().count() <= 40
        {
            retries.push((
                segment.start + (words * 500).clamp(1000, 2500),
                segment.end.min(segment.start + 25000),
            ));
        }
        previous = previous.max(segment.end);
    }
    if duration >= previous + 7000 {
        retries.push((previous, duration.min(previous + 25000)));
    }
    // Limit expensive second passes on long recordings with music or pauses.
    let mut attempts = 0;
    for (start, end) in retries {
        state.check()?;
        if attempts >= 5 {
            break;
        }
        if !audible(&wave, start, end).unwrap_or(false) {
            continue;
        }
        attempts += 1;
        state.set(format!("Проверяю речь с {}", clock(start / 1000)), -1.);
        if let Ok(mut recovered) = run(workspace, task, state, seconds, gpu, Some((start, end))) {
            recovered
                .retain(|part| part.start >= start && part.start < end && part.end <= end + 300);
            let words = recovered
                .iter()
                .map(|part| part.text.split_whitespace().count())
                .sum::<usize>();
            if words >= 4
                && recovered
                    .iter()
                    .any(|part| part.text.chars().any(|ch| ch.is_alphanumeric()))
            {
                if let Some(first) = recovered.first() {
                    if let Some(old) = segments
                        .iter_mut()
                        .find(|old| old.start < start && old.end > start)
                    {
                        old.end = first.start;
                    }
                }
                segments.extend(recovered);
            }
        }
        state.check()?;
    }
    segments.sort_by_key(|part| part.start);
    ensure!(!segments.is_empty(), "Не удалось распознать речь");
    Ok(segments)
}

fn audible(path: &Path, start: u64, end: u64) -> Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(44 + start * 32))?;
    let mut buffer = [0u8; 3200];
    let mut active = 0;
    for _ in 0..(end - start) / 100 {
        if file.read_exact(&mut buffer).is_err() {
            break;
        }
        let energy = buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                let sample = i16::from_le_bytes(*pair) as i64;
                sample * sample
            })
            .sum::<i64>();
        if energy > 1600 * 150 * 150 {
            active += 1;
        }
        if active >= 10 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn run(
    workspace: &Path,
    task: &ExportOptions,
    state: &State,
    seconds: u64,
    gpu: bool,
    window: Option<(u64, u64)>,
) -> Result<Vec<Segment>> {
    let model = MODELS[task.model];
    let search = if task.speech.quality && window.is_none() {
        "3"
    } else {
        "1"
    };
    let output = if window.is_some() {
        "review"
    } else if gpu {
        "accelerated"
    } else {
        "processor"
    };
    let mut command = Command::new(bin().join("whisper/whisper-cli.exe"));
    command
        .creation_flags(0x08000000)
        .current_dir(workspace)
        .arg("-m")
        .arg(bin().join(format!("ggml-{}.bin", model.to_lowercase())))
        .args([
            "-l",
            ["auto", "ru", "en", "uk"][task.lang],
            "-t",
            "6",
            "-bs",
            search,
            "-bo",
            search,
            "-pp",
            "-oj",
            "-of",
            output,
            "-f",
            "voice.wav",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if !gpu {
        command.arg("-ng");
    }
    if let Some((start, end)) = window {
        command
            .arg("-ot")
            .arg(start.to_string())
            .arg("-d")
            .arg((end - start).to_string());
        let stale = workspace.join("review.json");
        if stale.exists() {
            fs::remove_file(stale)?;
        }
    } else {
        state.set(format!("Загрузка Whisper {model}"), -1.);
    }
    let mut child = command
        .spawn()
        .context("Не удалось запустить локальный модуль whisper.cpp")?;
    let log = child.stderr.take().context("Нет канала прогресса")?;
    let progress = state.clone();
    let reader = thread::spawn(move || {
        let mut device = "CPU";
        let started = Instant::now();
        for line in BufReader::new(log).split(b'\n').map_while(Result::ok) {
            if window.is_some() {
                continue;
            }
            let text = String::from_utf8_lossy(&line);
            if text.contains("using CUDA") {
                device = "GPU";
            }
            if text.contains("processing '") {
                progress.set(format!("Whisper {model}  {device}"), 0.);
            }
            if let Some(percent) = text
                .split_once("progress =")
                .and_then(|(_, part)| part.trim().trim_end_matches('%').parse::<u32>().ok())
            {
                let fraction = percent.min(99) as f32 / 100.;
                let elapsed = started.elapsed().as_secs_f32().max(0.1);
                let done = (seconds as f32 * fraction) as u64;
                let speed = done as f32 / elapsed;
                let remaining = ((seconds - done) as f32 / speed.max(0.01)) as u64;
                let detail = if done > 0 {
                    format!(
                        "   {} / {}   {speed:.1}×   осталось ~{}",
                        clock(done),
                        clock(seconds),
                        clock(remaining)
                    )
                } else {
                    String::new()
                };
                progress.set(format!("Whisper {model}  {device}{detail}"), fraction);
            }
        }
    });
    let result = loop {
        if state.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            anyhow::bail!("Остановлено");
        }
        if let Some(exit) = child.try_wait()? {
            break exit;
        }
        thread::sleep(Duration::from_millis(100));
    };
    let _ = reader.join();
    ensure!(result.success(), "Ошибка распознавания whisper.cpp");
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(workspace.join(format!("{output}.json")))?)?;
    let mut segments = Vec::new();
    for row in json["transcription"]
        .as_array()
        .context("Нет расшифровки")?
    {
        let text = row["text"].as_str().unwrap_or_default().trim();
        if !text.is_empty() {
            segments.push(Segment {
                start: row["offsets"]["from"]
                    .as_u64()
                    .context("Нет начала фрагмента")?,
                end: row["offsets"]["to"]
                    .as_u64()
                    .context("Нет конца фрагмента")?,
                text: text.into(),
            });
        }
    }

    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skips_silence_and_short_impulses() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("test.wav");
        let mut wave = vec![0u8; 44 + 32000 * 3];
        wave[44..44 + 3200].fill(40);
        wave[44 + 32000 * 2..].fill(10);
        fs::write(&path, wave)?;
        assert!(!audible(&path, 0, 2000)?);
        assert!(audible(&path, 2000, 3000)?);
        Ok(())
    }
}
