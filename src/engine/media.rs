use super::{bin, State};
use anyhow::{bail, ensure, Result};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
pub(super) fn convert(inputs: &[PathBuf], output: &Path, codec: &str, state: &State) -> Result<()> {
    let mut command = Command::new(bin().join("ffmpeg.exe"));
    command
        .creation_flags(0x08000000)
        .args(["-nostdin", "-v", "error", "-y"]);
    for input in inputs {
        command
            .args(["-protocol_whitelist", "file,pipe", "-i"])
            .arg(input);
    }
    let extension = output.extension().unwrap().to_string_lossy();
    if matches!(&*extension, "mkv" | "mp4") {
        command.args(["-map", "0:v:0", "-c:v", "copy"]);
    }
    command.args(["-map", &format!("{}:a:0", inputs.len() - 1), "-c:a"]);
    let codec_arguments: &[&str] = match &*extension {
        "mp3" => &["libmp3lame", "-b:a", "192k"],
        "mkv" => &["copy"],
        "opus" => &["libopus", "-b:a", "128k"],
        "wav" if codec == "speech" => &[
            "pcm_s16le",
            "-ar",
            "16000",
            "-ac",
            "1",
            "-map_metadata",
            "-1",
        ],
        "wav" => &["pcm_s16le", "-rf64", "auto"],
        "flac" => &["flac"],
        "pcm" => &["pcm_s16le", "-ar", "16000", "-ac", "1", "-f", "s16le"],
        _ if codec.starts_with("mp4a") => &["copy"],
        _ => &["aac", "-b:a", "192k"],
    };
    let log = output.with_extension("log");
    let mut child = command
        .args(codec_arguments)
        .arg(output)
        .stderr(fs::File::create(&log)?)
        .stdout(Stdio::null())
        .spawn()?;
    loop {
        if state.check().is_err() {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Остановлено")
        }
        if let Some(code) = child.try_wait()? {
            ensure!(
                code.success(),
                "FFmpeg: {}",
                fs::read_to_string(log).unwrap_or_default()
            );
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}
