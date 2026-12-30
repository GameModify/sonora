//! YouTube list discovery and sequential export. Never persist signed media URLs.
use super::{download, export, inspect, lookup, ExportOptions, Source, State, VIDEO};
use anyhow::{ensure, Context, Result};
use serde_json::Value;
use std::path::PathBuf;

pub struct Playlist {
    pub cover: String,
    pub title: String,
    pub entries: Vec<Episode>,
}
#[derive(Clone)]
pub struct Episode {
    pub cover: String,
    pub number: usize,
    pub title: String,
    id: String,
}
pub struct BatchResult {
    pub files: Vec<PathBuf>,
    pub completed: usize,
    pub failed: Vec<String>,
}

pub fn playlist_link(source: &str) -> Option<(String, bool)> {
    let address = download::address(source).ok()?;
    let host = address.host_str()?;
    if host.ends_with("twitch.tv") {
        return None;
    }
    let id = address.query_pairs().find(|(name, _)| name == "list")?.1;
    if id.is_empty() || !valid_id(&id) {
        return None;
    }
    let video = address
        .query_pairs()
        .any(|(name, value)| name == "v" && !value.is_empty())
        || address.path().starts_with("/shorts/")
        || address.path().starts_with("/embed/")
        || host.ends_with("youtu.be") && address.path().len() > 1;
    Some((format!("https://www.youtube.com/playlist?list={id}"), video))
}
fn valid_id(id: &str) -> bool {
    id.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub fn list(url: &str, proxy: &str, state: &State) -> Result<Playlist> {
    let (_, body) = lookup::query(url, proxy, true, false, state)?;
    decode(&serde_json::from_slice(&body)?)
}
fn decode(data: &Value) -> Result<Playlist> {
    let rows = data["entries"].as_array().context("Нет списка видео")?;
    ensure!(rows.len() <= 1000, "Поддерживаются плейлисты до 1000 видео");
    let entries: Vec<_> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let id = row["id"].as_str()?;
            if id.len() != 11
                || !valid_id(id)
                || matches!(
                    row["availability"].as_str(),
                    Some("private" | "premium_only" | "subscriber_only" | "needs_auth")
                )
                || matches!(row["live"].as_str(), Some("is_live" | "is_upcoming"))
            {
                return None;
            }
            let title = row["title"]
                .as_str()
                .filter(|text| !text.is_empty())
                .unwrap_or(id);
            Some(Episode {
                cover: row["cover"].as_str().unwrap_or_default().into(),
                number: index + 1,
                title: title.into(),
                id: id.into(),
            })
        })
        .collect();
    ensure!(!entries.is_empty(), "В плейлисте нет доступных видео");
    Ok(Playlist {
        cover: data["cover"].as_str().unwrap_or_default().into(),
        title: data["title"]
            .as_str()
            .filter(|title| !title.is_empty())
            .unwrap_or("Плейлист YouTube")
            .into(),
        entries,
    })
}
impl Episode {
    pub fn filename(&self, prefix: &str) -> String {
        let title = if prefix.trim().is_empty() {
            &self.title
        } else {
            prefix.trim()
        };
        format!("{:03} - {title}", self.number)
    }
    fn save(
        &self,
        mut task: ExportOptions,
        proxy: &str,
        limit: u32,
        state: &State,
    ) -> Result<Vec<PathBuf>> {
        let info = inspect(
            &format!("https://www.youtube.com/watch?v={}", self.id),
            proxy,
            false,
            state,
        )?;
        let format = task.formats.first().context("Выберите формат")?;
        let video = VIDEO.contains(&format.as_str());
        let choices = info.options(video, format);
        let index = if video {
            info.choose(&choices, limit)
                .context("Нет разрешения в заданных пределах")?
        } else {
            0
        };
        let parts = &choices.get(index).context("Нет доступной дорожки")?.1;
        task.name = self.filename(&task.name);
        export(
            Source::Remote {
                info: &info,
                parts,
                proxy,
            },
            &task,
            state,
        )
    }
}
pub fn batch(
    episodes: Vec<Episode>,
    task: ExportOptions,
    proxy: &str,
    limit: u32,
    mut state: State,
) -> Result<BatchResult> {
    ensure!(!episodes.is_empty(), "Выберите хотя бы одно видео");
    let mut result = BatchResult {
        files: vec![],
        completed: 0,
        failed: vec![],
    };
    for (index, episode) in episodes.iter().enumerate() {
        state.check()?;
        state.prefix = format!("{}/{}   ", index + 1, episodes.len());
        state.set("Получаю форматы…", -1.);
        match episode.save(task.clone(), proxy, limit, &state) {
            Ok(files) => {
                result.completed += 1;
                result.files.extend(files);
            }
            Err(error) => {
                state.check()?;
                let reason = if proxy.is_empty() {
                    error.to_string()
                } else {
                    "Проверьте доступность видео и прокси".into()
                };
                result
                    .failed
                    .push(format!("№{}  {}", episode.number, reason));
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_single_and_mixed_links() {
        assert_eq!(
            playlist_link("https://youtu.be/abcdefghijk?list=PLabc-01&index=3"),
            Some((
                "https://www.youtube.com/playlist?list=PLabc-01".into(),
                true
            ))
        );
        assert!(
            !playlist_link("https://youtube.com/playlist?list=PLabc")
                .unwrap()
                .1
        );
        assert!(playlist_link("https://www.youtube.com/watch?v=abcdefghijk").is_none());
        assert!(playlist_link("https://twitch.tv/videos/12?list=test").is_none());
        assert!(playlist_link("https://fakeyoutube.com/playlist?list=test").is_none());
    }
    #[test]
    fn unavailable_entries_keep_original_numbering() {
        let data = serde_json::json!({"entries":[null,{"id":"abcdefghijk","availability":"private"},{"id":"abcdefghij2","title":"Серия"},{"id":"abcdefghij3","live":"is_live"}]});
        let list = decode(&data).unwrap();
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].filename(""), "003 - Серия");
        assert_eq!(list.entries[0].filename("Шоу"), "003 - Шоу");
    }
}
