//! Run blocking platform requests in another instance of Sonora. Both the
//! credentials and the response stay in anonymous pipes, never in argv or files.
use super::{download, State};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

pub fn worker() -> Result<()> {
    let request: Value = serde_json::from_reader(std::io::stdin().lock())?;
    let (failed, poster, payload) = match download::fetch(
        request["url"].as_str().context("URL")?,
        request["proxy"].as_str().context("Proxy")?,
        request["playlist"] == true,
        request["poster"] == true,
    ) {
        Ok((poster, payload)) => (false, poster, payload),
        Err(error) => (true, vec![], error.to_string()),
    };
    let mut output = std::io::stdout().lock();
    output.write_all(&[u8::from(failed)])?;
    output.write_all(&(poster.len() as u32).to_le_bytes())?;
    output.write_all(&poster)?;
    output.write_all(payload.as_bytes())?;
    output.flush()?;
    Ok(())
}

pub(super) fn query(
    url: &str,
    proxy: &str,
    playlist: bool,
    poster: bool,
    state: &State,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let request = json!({"url":url,"proxy":proxy,"playlist":playlist,"poster":poster});
    let executable = std::env::current_exe()?;
    #[cfg(test)]
    let executable = std::env::var_os("SONORA_TEST_EXE")
        .map(std::path::PathBuf::from)
        .unwrap_or(executable);
    let mut command = Command::new(executable);
    command.arg("--sonora-inspect");
    let bytes = exchange(&mut command, &request, state)?;
    let (failed, bytes) = bytes.split_first().context("Нет ответа от загрузчика")?;
    let size = u32::from_le_bytes(
        bytes
            .get(..4)
            .context("Нет ответа от загрузчика")?
            .try_into()?,
    ) as usize;
    ensure!(
        size <= 4194304 && bytes.len() > 4 + size,
        "Неполный ответ загрузчика"
    );
    let (poster, body) = bytes[4..].split_at(size);
    ensure!(*failed == 0, "{}", String::from_utf8_lossy(body));
    Ok((poster.to_vec(), body.to_vec()))
}

fn exchange(command: &mut Command, request: &Value, state: &State) -> Result<Vec<u8>> {
    state.check()?;
    let mut child = command
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    // Drain stdout while waiting, including large manifests. A blocked socket
    // must not delay cancellation or leak the previous result into another job.
    let transfer = thread::spawn({
        let message = request.to_string();
        move || -> Result<_> {
            input.write_all(message.as_bytes())?;
            drop(input);
            let mut bytes = Vec::new();
            output.take(128 * 1024 * 1024).read_to_end(&mut bytes)?;
            Ok(bytes)
        }
    });
    let outcome = (|| -> Result<()> {
        loop {
            state.check()?;
            if let Some(status) = child.try_wait()? {
                ensure!(status.success(), "Не удалось получить данные о записи");
                return Ok(());
            }
            thread::sleep(Duration::from_millis(35));
        }
    })();
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let data = transfer
        .join()
        .map_err(|_| anyhow::anyhow!("Ошибка обмена данными"))?;
    outcome?;
    state.check()?;
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancels_blocking_worker() {
        let state = State::default();
        let stop = state.stop.clone();
        let mut command = Command::new("powershell.exe");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Start-Sleep -Seconds 15",
        ]);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(160));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let start = std::time::Instant::now();
        assert_eq!(
            exchange(&mut command, &json!({}), &state)
                .unwrap_err()
                .to_string(),
            "Остановлено"
        );
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
