//! Platform-independent quality selection. The downloader owns each track's
//! opaque payload. Choices only reference indices in the original track list.
pub(super) struct Track<Payload> {
    pub data: Payload,
    pub label: String,
    pub audio: String,
    pub height: u32,
    pub fps: u32,
    pub avc: bool,
    pub bytes: f64,
}

pub struct Choice {
    pub label: String,
    pub parts: Vec<usize>,
    pub height: u32,
}
pub fn preferred_video(choices: &[Choice], limit: u32) -> Option<usize> {
    preferred_index(choices.iter().map(|choice| choice.height), limit)
}
fn preferred_index(heights: impl Iterator<Item = u32>, limit: u32) -> Option<usize> {
    heights
        .enumerate()
        .filter(|(_, height)| limit == 0 || *height <= limit)
        .max_by_key(|(index, height)| (*height, std::cmp::Reverse(*index)))
        .map(|(index, _)| index)
}
pub(super) fn options<Payload>(
    tracks: &[Track<Payload>],
    video: bool,
    extension: &str,
) -> Vec<Choice> {
    let mut ids: Vec<_> = (0..tracks.len()).collect();
    let mut audio_indices: Vec<_> = ids
        .iter()
        .copied()
        .filter(|&index| tracks[index].height == 0)
        .collect();
    if matches!(extension, "MP4" | "M4A") {
        audio_indices.sort_by_key(|&index| !tracks[index].audio.starts_with("mp4a"));
    }
    ids.sort_by_key(|&index| {
        let track = &tracks[index];
        std::cmp::Reverse((track.height, track.fps, track.avc))
    });
    let mut seen = std::collections::HashSet::new();
    let mut choices = vec![];
    for index in if video { ids } else { audio_indices.clone() } {
        let track = &tracks[index];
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
            .map(|&audio_index| tracks[audio_index].bytes)
            .sum::<f64>()
            / 1048576.;
        let approx = if megabytes >= 1024. {
            format!("   ≈ {:.2} ГБ", megabytes / 1024.)
        } else if megabytes > 0. {
            format!("   ≈ {:.1} МБ", megabytes)
        } else {
            String::new()
        };
        choices.push(Choice {
            label: format!("{}{approx}", track.label),
            parts,
            height: track.height,
        });
    }
    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolution_is_a_ceiling_and_not_a_menu_position() {
        let choose = |values: Vec<u32>, limit| preferred_index(values.into_iter(), limit);
        assert_eq!(choose(vec![2160, 1080, 720, 720, 480], 720), Some(2));
        assert_eq!(choose(vec![1080, 480, 360], 720), Some(1));
        assert_eq!(choose(vec![1080], 720), None);
        assert_eq!(choose(vec![360, 720], 0), Some(1));
    }

    fn track(label: &str, height: u32, audio: &str) -> Track<()> {
        Track {
            label: label.into(),
            height,
            audio: audio.into(),
            data: (),
            fps: 30,
            avc: true,
            bytes: 0.,
        }
    }
    #[test]
    fn mp4_prefers_aac_without_changing_original_indices() {
        let tracks = [
            track("Opus", 0, "opus"),
            track("720p", 720, "none"),
            track("AAC", 0, "mp4a.40.2"),
        ];
        assert_eq!(options(&tracks, true, "MP4")[0].parts, [1, 2]);
        assert_eq!(options(&tracks, true, "MKV")[0].parts, [1, 0]);
        assert_eq!(options(&tracks, false, "M4A")[0].parts, [2]);
    }
    #[test]
    fn skip_silent_streams_and_keep_muxed_audio() {
        let tracks = [track("1080p", 1080, "none"), track("720p", 720, "aac")];
        let choices = options(&tracks, true, "MP4");
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].parts, [1]);
        assert_eq!(preferred_video(&choices, 720), Some(0));
    }
    #[test]
    fn sorting_and_deduplication_preserve_the_download_target() {
        let tracks = [
            track("720p", 720, "aac"),
            track("1080p", 1080, "aac"),
            track("720p", 720, "aac"),
        ];
        let choices = options(&tracks, true, "MP4");
        assert_eq!(choices.len(), 2);
        let index = preferred_video(&choices, 720).unwrap();
        assert_eq!(index, 1);
        assert_eq!(choices[index].parts, [0]);
    }
}
