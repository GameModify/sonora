//! The downloader owns all platform requests, including thumbnails.
use super::{
    bin,
    runtime::{dict, runtime},
    State,
};
use anyhow::{ensure, Context, Result};
use pyo3::{
    prelude::*,
    types::{PyDict, PyList},
};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc},
    time::Instant,
};
#[pyclass]
struct Hook {
    state: State,
    last: Instant,
    part: String,
}
#[pymethods]
impl Hook {
    fn __call__(&mut self, event: &Bound<'_, PyAny>) -> PyResult<()> {
        if self.state.stop.load(Ordering::Relaxed) {
            return Err(pyo3::exceptions::PyInterruptedError::new_err("Остановлено"));
        }
        if self.last.elapsed().as_millis() > 150 {
            self.last = Instant::now();
            let metric = |field: &str| {
                event
                    .get_item(field)
                    .and_then(|value| value.extract::<f32>())
                    .unwrap_or_default()
            };
            let total = metric("total_bytes").max(metric("total_bytes_estimate"));
            let received = metric("downloaded_bytes");
            self.state.set(
                format!(
                    "{}    {:.1} МБ    {:.1} МБ/с",
                    self.part,
                    received / 1048576.,
                    metric("speed") / 1048576.
                ),
                if total > 0. {
                    (received / total).min(1.)
                } else {
                    -1.
                },
            );
        }
        Ok(())
    }
}
fn engine<'a>(py: Python<'a>, proxy: &str, hook: Option<Hook>) -> Result<Bound<'a, PyAny>> {
    runtime(py)?;
    let options = dict(
        py,
        json!({"proxy":proxy,"logtostderr":true,"noprogress":true,"quiet":true,"no_warnings":true,"cachedir":false,
 "js_runtimes":{"node":{"path":bin().join("node.exe")}},"noplaylist":true,"playlistend":1,
 "socket_timeout":16,"retries":3,"fragment_retries":5,"concurrent_fragment_downloads":8,
 "hls_prefer_native":true,"skip_unavailable_fragments":false,"fixup":"never","color":"no_color",
 "ffmpeg_location":bin().join("disabled-network-helper"),"format":"bv*+ba/b"}),
    )?;
    if let Some(callback) = hook {
        options.set_item("progress_hooks", PyList::new(py, [Py::new(py, callback)?])?)?;
    }
    Ok(py
        .import("yt_dlp")?
        .getattr("YoutubeDL")?
        .call1((options,))?)
}
/// Exercise the same transport and certificate verification used for media.
pub fn check_proxy(proxy: &str) -> Result<()> {
    probe(proxy, "https://www.youtube.com/generate_204", 204)
}
fn probe(proxy: &str, endpoint: &str, expected: u16) -> Result<()> {
    ensure!(!proxy.is_empty(), "Не выбран прокси");
    Python::with_gil(|py| {
        let downloader = engine(py, proxy, None)?;
        downloader
            .getattr("params")?
            .set_item("socket_timeout", 6)?;
        let response = downloader.call_method1("urlopen", (endpoint,))?;
        let status = response.getattr("status")?.extract::<u16>()?;
        response.call_method0("close")?;
        ensure!(status == expected, "Неожиданный ответ");
        Ok(())
    })
}
fn text(record: &Bound<PyAny>, key: &str) -> String {
    record
        .get_item(key)
        .and_then(|value| value.extract())
        .unwrap_or_default()
}
fn number(record: &Bound<PyAny>, key: &str) -> f64 {
    record
        .get_item(key)
        .and_then(|value| value.extract())
        .unwrap_or_default()
}
struct Track {
    data: Py<PyAny>,
    pub label: String,
    pub audio: String,
    pub height: u32,
    pub fps: u32,
    pub avc: bool,
    pub bytes: f64,
}
pub struct Info {
    pub title: String,
    pub by: String,
    pub poster: Vec<u8>,
    tracks: Vec<Track>,
}
fn preferred_index(heights: impl Iterator<Item = u32>, limit: u32) -> Option<usize> {
    heights
        .enumerate()
        .filter(|(_, height)| limit == 0 || *height <= limit)
        .max_by_key(|(index, height)| (*height, std::cmp::Reverse(*index)))
        .map(|(index, _)| index)
}
impl Info {
    pub fn height(&self, parts: &[usize]) -> u32 {
        parts
            .first()
            .and_then(|index| self.tracks.get(*index))
            .map_or(0, |track| track.height)
    }
    pub fn choose(&self, choices: &[(String, Vec<usize>)], limit: u32) -> Option<usize> {
        preferred_index(choices.iter().map(|(_, parts)| self.height(parts)), limit)
    }
    pub fn options(&self, video: bool, extension: &str) -> Vec<(String, Vec<usize>)> {
        let mut ids: Vec<_> = (0..self.tracks.len()).collect();
        let mut audio_indices: Vec<_> = ids
            .iter()
            .copied()
            .filter(|&index| self.tracks[index].height == 0)
            .collect();
        if matches!(extension, "MP4" | "M4A") {
            audio_indices.sort_by_key(|&index| !self.tracks[index].audio.starts_with("mp4a"));
        }
        ids.sort_by_key(|&index| {
            let track = &self.tracks[index];
            std::cmp::Reverse((track.height, track.fps, track.avc))
        });
        let mut seen = std::collections::HashSet::new();
        let mut choices = vec![];
        for index in if video { ids } else { audio_indices.clone() } {
            let track = &self.tracks[index];
            if (track.height > 0) != video || !seen.insert(track.label.clone()) {
                continue;
            }
            let mut parts = vec![index];
            if track.audio == "none" {
                if let Some(&audio_index) = audio_indices.first() {
                    parts.push(audio_index)
                } else {
                    continue;
                }
            }
            let megabytes = parts
                .iter()
                .map(|&audio_index| self.tracks[audio_index].bytes)
                .sum::<f64>()
                / 1048576.;
            let approx = if megabytes >= 1024. {
                format!("   ≈ {:.2} ГБ", megabytes / 1024.)
            } else if megabytes > 0. {
                format!("   ≈ {:.1} МБ", megabytes)
            } else {
                String::new()
            };
            choices.push((format!("{}{approx}", track.label), parts));
        }
        choices
    }
}
pub(super) fn address(source_url: &str) -> Result<url::Url> {
    let address = url::Url::parse(source_url.trim())
        .context("Вставьте ссылку на YouTube или запись Twitch")?;
    let host = address.host_str().unwrap_or("");
    ensure!(
        matches!(address.scheme(), "http" | "https")
            && ["youtube.com", "youtu.be", "twitch.tv"]
                .iter()
                .any(|domain| host == *domain || host.ends_with(&format!(".{domain}"))),
        "Нужна ссылка YouTube или Twitch"
    );
    if host.ends_with("twitch.tv") {
        ensure!(
            address.path().starts_with("/videos/"),
            "Нужна запись Twitch вида twitch.tv/videos/123456"
        )
    }
    Ok(address)
}
fn thumbnail(record: &Bound<PyAny>) -> String {
    let Ok(items) = record.get_item("thumbnails") else {
        return text(record, "thumbnail");
    };
    let Ok(items) = items.downcast::<PyList>() else {
        return String::new();
    };
    items
        .iter()
        .filter(|item| number(item, "width") <= 640.)
        .max_by_key(|item| number(item, "width") as u32)
        .map(|item| text(&item, "url"))
        .unwrap_or_default()
}

pub fn cover(url: &str, proxy: &str) -> Result<Vec<u8>> {
    let address = url::Url::parse(url)?;
    ensure!(
        address.scheme() == "https"
            && address
                .host_str()
                .is_some_and(|host| host.ends_with(".ytimg.com") || host.ends_with(".ggpht.com")),
        "Недоступная обложка"
    );
    Python::with_gil(|py| {
        let client = engine(py, proxy, None)?;
        client.getattr("params")?.set_item("socket_timeout", 5)?;
        let response = client.call_method1("urlopen", (url,))?;
        let data = response
            .call_method1("read", (2 * 1024 * 1024,))
            .and_then(|bytes| bytes.extract());
        let _ = response.call_method0("close");
        Ok(data?)
    })
}

pub(super) fn fetch(
    source_url: &str,
    proxy: &str,
    playlist: bool,
    with_poster: bool,
) -> Result<(Vec<u8>, String)> {
    let address = address(source_url)?;
    Python::with_gil(|py| -> Result<_> {
        let downloader = engine(py, proxy, None)?;
        let params = downloader.getattr("params")?;
        params.set_item("socket_timeout", 10)?;
        params.set_item("extractor_retries", 1)?;
        if playlist {
            params.set_item("noplaylist", false)?;
            params.del_item("playlistend")?;
            params.set_item("extract_flat", "in_playlist")?;
            params.set_item("playlist_items", "1:1001")?;
            params.set_item("ignoreerrors", true)?;
        }
        let info = downloader.call_method1("extract_info", (address.as_str(), false))?;
        if playlist {
            let entries = info
                .get_item("entries")
                .context("Не удалось получить плейлист YouTube")?;
            let mut videos = Vec::new();
            for entry in entries.try_iter()? {
                let entry = entry?;
                let id = text(&entry, "id");
                videos.push(json!({
                    "id": id,
                    "cover":thumbnail(&entry),
                    "title": text(&entry,"title"),
                    "live": text(&entry,"live_status"),
                    "availability": text(&entry,"availability")
                }));
            }
            return Ok((
                vec![],
                json!({"title":text(&info,"title"),"entries":videos,"cover":thumbnail(&info)})
                    .to_string(),
            ));
        }
        ensure!(
            !info
                .get_item("is_live")
                .and_then(|value| value.is_truthy())
                .unwrap_or(false)
                && info.get_item("entries").is_err(),
            "Нужна отдельная завершённая запись"
        );
        let mut poster = vec![];
        let thumbnail_url = text(&info, "thumbnail");
        if with_poster && thumbnail_url.starts_with("https://") {
            if let Ok(response) = downloader.call_method1("urlopen", (thumbnail_url,)) {
                poster = response
                    .call_method1("read", (4194304,))
                    .and_then(|bytes| bytes.extract())
                    .unwrap_or_default();
                let _ = response.call_method0("close");
            }
        }

        let record = PyDict::new(py);
        for key in [
            "id",
            "title",
            "uploader",
            "duration",
            "extractor",
            "extractor_key",
            "http_headers",
            "webpage_url",
            "formats",
        ] {
            if let Ok(value) = info.get_item(key) {
                record.set_item(key, value)?;
            }
        }
        let safe = downloader.call_method1("sanitize_info", (record,))?;
        let encoded = py
            .import("json")?
            .call_method1("dumps", (safe,))?
            .extract()?;
        Ok((poster, encoded))
    })
}
pub fn inspect(source_url: &str, proxy: &str, poster: bool, state: &State) -> Result<Arc<Info>> {
    let (poster, body) = super::lookup::query(source_url, proxy, false, poster, state)?;
    Python::with_gil(|py| -> Result<_> {
        runtime(py)?;
        let info = py
            .import("json")?
            .call_method1("loads", (pyo3::types::PyBytes::new(py, &body),))?;
        let title = text(&info, "title");
        let seconds = number(&info, "duration") as u64;
        let by = format!(
            "{}   {}:{:02}:{:02}   {}",
            text(&info, "uploader"),
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60,
            text(&info, "extractor_key")
        );
        let mut tracks = vec![];
        for format in info
            .get_item("formats")?
            .downcast::<PyList>()
            .map_err(|_| anyhow::anyhow!("Нет списка форматов"))?
            .iter()
            .rev()
        {
            if !matches!(
                text(&format, "protocol").as_str(),
                "https" | "http" | "m3u8" | "m3u8_native" | "http_dash_segments"
            ) || format
                .get_item("has_drm")
                .and_then(|value| value.is_truthy())
                .unwrap_or(false)
            {
                continue;
            }
            let video_codec = text(&format, "vcodec");
            let audio = text(&format, "acodec");
            let height = number(&format, "height") as u32;
            let fps = number(&format, "fps").round() as u32;
            let label = if height > 0 && video_codec != "none" {
                format!(
                    "{height}p, {fps} fps, {}",
                    video_codec
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .replace("avc1", "H.264")
                        .replace("av01", "AV1")
                        .replace("vp09", "VP9")
                        .replace("vp9", "VP9")
                )
            } else if height == 0 && video_codec == "none" && audio != "none" {
                format!(
                    "{}, {:.0} кбит/с  {} {}",
                    if audio.starts_with("mp4a") {
                        "AAC"
                    } else {
                        &audio
                    },
                    number(&format, "abr").max(number(&format, "tbr")),
                    text(&format, "language"),
                    if text(&format, "format_note").contains("DRC") {
                        "DRC"
                    } else {
                        ""
                    }
                )
            } else {
                continue;
            };
            let bytes = number(&format, "filesize").max(number(&format, "filesize_approx"));
            let data = PyDict::new(py);
            for field in [
                "id",
                "title",
                "extractor",
                "extractor_key",
                "http_headers",
                "webpage_url",
                "duration",
            ] {
                if let Ok(value) = info.get_item(field) {
                    data.set_item(field, value)?
                }
            }
            data.call_method1("update", (&format,))?;
            tracks.push(Track {
                data: data.into_any().unbind(),
                label,
                audio,
                height,
                fps,
                avc: video_codec.starts_with("avc"),
                bytes,
            });
        }
        ensure!(!tracks.is_empty(), "Нет доступных дорожек");
        Ok(Arc::new(Info {
            title,
            by,
            poster,
            tracks,
        }))
    })
}

pub(super) fn download_tracks(
    info: &Info,
    parts: &[usize],
    proxy: &str,
    dir: &Path,
    state: &State,
) -> Result<(Vec<PathBuf>, String)> {
    let mut inputs = vec![];
    let mut codec = String::new();
    for (position, track_id) in parts.iter().enumerate() {
        state.check()?;
        let track = &info.tracks[*track_id];
        codec = track.audio.clone();
        let track_path = dir.join(format!("stream{position}.bin"));
        let part = format!("Загрузка {}/{}", position + 1, parts.len());
        state.set(&part, -1.);
        Python::with_gil(|py| -> Result<()> {
            let downloader = engine(
                py,
                proxy,
                Some(Hook {
                    part,
                    state: state.clone(),
                    last: Instant::now(),
                }),
            )?;
            let result = downloader.call_method1("dl", (&track_path, track.data.bind(py)))?;
            ensure!(
                result.get_item(0)?.is_truthy()? && track_path.is_file(),
                "Не удалось получить дорожку"
            );
            Ok(())
        })?;
        inputs.push(track_path);
    }

    Ok((inputs, codec))
}

#[cfg(test)]
mod proxy_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };
    #[test]
    #[ignore = "requires bundled yt-dlp"]
    fn uses_supplied_proxy_and_rejects_failed_auth() {
        for status in ["204 No Content", "407 Proxy Authentication Required"] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            listener.set_nonblocking(true).unwrap();
            let worker = thread::spawn(move || {
                let started = Instant::now();
                loop {
                    if let Ok((mut stream, _)) = listener.accept() {
                        stream.set_nonblocking(false).unwrap();
                        stream
                            .set_read_timeout(Some(Duration::from_secs(3)))
                            .unwrap();
                        let mut data = [0; 4096];
                        let count = stream.read(&mut data).unwrap();
                        assert!(data[..count].starts_with(b"GET http://sonora.invalid/"));
                        write!(
                            stream,
                            "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                        .unwrap();
                        return;
                    }
                    assert!(started.elapsed() < Duration::from_secs(10));
                    thread::sleep(Duration::from_millis(10));
                }
            });
            let result = probe(&format!("http://{address}"), "http://sonora.invalid/", 204);
            assert_eq!(result.is_ok(), status.starts_with("204"), "{result:?}");
            worker.join().unwrap();
        }
    }
}
#[test]
fn resolution_is_a_ceiling_and_not_a_menu_position() {
    let choose = |values: Vec<u32>, limit| preferred_index(values.into_iter(), limit);
    assert_eq!(choose(vec![2160, 1080, 720, 720, 480], 720), Some(2));
    assert_eq!(choose(vec![1080, 480, 360], 720), Some(1));
    assert_eq!(choose(vec![1080], 720), None);
    assert_eq!(choose(vec![360, 720], 0), Some(1));
}
