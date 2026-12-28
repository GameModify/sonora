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
