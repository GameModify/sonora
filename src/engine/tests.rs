//! Optional offline integration check using a generated clip.
use super::*;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[test]
#[ignore = "requires SONORA_TEST_BIN containing ffmpeg.exe"]
fn exports_requested_formats_without_overwriting() -> Result<()> {
    let workspace = tempfile::tempdir()?;
    let folder = workspace.path();
    let clip = folder.join("source.mp4");
    let status = Command::new(bin().join("ffmpeg.exe"))
        .creation_flags(0x08000000)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=size=320x240:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
        ])
        .arg(&clip)
        .status()?;
    ensure!(status.success(), "Fixture creation failed");
    let task = || Task {
        speech: SpeechOptions::default(),
        info: None,
        parts: vec![],
        local: Some(clip.clone()),
        folder: folder.to_owned(),
        name: "Проверка.mp3".into(),
        formats: vec!["MKV".into(), "MP3".into()],
        lang: 0,
        model: 1,
        translate: false,
        proxy: String::new(),
    };
    fs::write(folder.join("Проверка.mp3"), b"keep")?;
    let outputs = export(task(), State::default())?;
    assert_eq!(
        outputs,
        vec![
            folder.join("Проверка (2).mkv"),
            folder.join("Проверка (2).mp3")
        ]
    );
    assert_eq!(fs::read(folder.join("Проверка.mp3"))?, b"keep");
    assert!(fs::read(&outputs[0])?.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]));
    assert!(fs::read(&outputs[1])?.starts_with(b"ID3"));
    Ok(())
}

#[test]
#[ignore = "requires SONORA_TEST_EXE and a public YouTube playlist in SONORA_TEST_LIST"]
fn exports_nonconsecutive_episodes() -> Result<()> {
    let state = State::default();
    let playlist = list(&std::env::var("SONORA_TEST_LIST")?, "", &state)?;
    ensure!(playlist.entries.len() >= 3, "Expected at least three items");
    let workspace = tempfile::tempdir()?;
    let task = Task {
        speech: SpeechOptions::default(),
        info: None,
        parts: vec![],
        local: None,
        folder: workspace.path().to_owned(),
        name: "Sample".into(),
        formats: vec!["MP4".into()],
        lang: 0,
        model: 0,
        translate: false,
        proxy: String::new(),
    };
    let episodes = vec![playlist.entries[0].clone(), playlist.entries[2].clone()];
    let names: Vec<_> = episodes
        .iter()
        .map(|episode| format!("{}.mp4", episode.filename("Sample")))
        .collect();
    let result = batch(episodes, task, 720, state)?;
    ensure!(result.failed.is_empty(), "{:?}", result.failed);
    assert_eq!(result.completed, 2);
    let dimensions = regex::Regex::new(r"\b\d{2,5}x(\d{2,5})\b")?;
    for (file, name) in result.files.iter().zip(names) {
        assert_eq!(file.file_name().unwrap().to_string_lossy(), name);
        let probe = Command::new(bin().join("ffmpeg.exe"))
            .creation_flags(0x08000000)
            .arg("-i")
            .arg(file)
            .output()?;
        let description = String::from_utf8_lossy(&probe.stderr);
        ensure!(
            description.contains("Audio:") && description.contains("Video:"),
            "Incomplete output"
        );
        let height =
            dimensions.captures(&description).context("No dimensions")?[1].parse::<u32>()?;
        println!("{name}: {height}p");
        assert!(height <= 720);
    }
    Ok(())
}

#[test]
#[ignore = "requires SONORA_TEST_EXE with bundled yt-dlp"]
fn cancels_unresponsive_format_request() -> Result<()> {
    use std::{
        net::TcpListener,
        thread,
        time::{Duration, Instant},
    };
    ensure!(
        std::env::var_os("SONORA_TEST_EXE").is_some(),
        "Set SONORA_TEST_EXE"
    );
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let proxy = format!("http://{}", listener.local_addr()?);
    let state = State::default();
    let stop = state.stop.clone();
    let worker = thread::spawn(move || {
        inspect(
            "https://www.youtube.com/watch?v=abcdefghijk",
            &proxy,
            true,
            &state,
        )
    });
    let started = Instant::now();
    let _peer = loop {
        if let Ok((peer, _)) = listener.accept() {
            break peer;
        }
        if started.elapsed() > Duration::from_secs(12) || worker.is_finished() {
            stop.store(true, Ordering::Relaxed);
            anyhow::bail!("No request received");
        }
        thread::sleep(Duration::from_millis(10));
    };
    let clicked = Instant::now();
    stop.store(true, Ordering::Relaxed);
    let result = worker.join().unwrap();
    assert_eq!(result.err().unwrap().to_string(), "Остановлено");
    println!("Cancellation took {:?}", clicked.elapsed());
    assert!(clicked.elapsed() < Duration::from_secs(2));
    Ok(())
}
