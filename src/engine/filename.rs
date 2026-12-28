pub fn clean(requested: &str) -> String {
    let mut name = requested.trim().trim_end_matches('.').to_string();
    if let Some((stem, extension)) = name.rsplit_once('.') {
        if ["mp3", "mp4", "mkv", "wav", "m4a", "flac", "opus", "txt"]
            .contains(&extension.to_ascii_lowercase().as_str())
        {
            name = stem.into()
        }
    }
    let mut safe_name = name
        .chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .take(105)
        .collect::<String>()
        .trim_matches([' ', '.'])
        .to_string();
    if safe_name.is_empty() {
        safe_name = "Sonora".into()
    }
    let upper = safe_name.split('.').next().unwrap().trim().to_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || ((upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.len() == 4
            && upper.ends_with(|character: char| character.is_ascii_digit()))
    {
        safe_name.insert(0, '_')
    }
    safe_name
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn respects_custom_name_and_removes_duplicate_extension() {
        assert_eq!(clean("Стрим 01.mp3"), "Стрим 01");
        assert_eq!(clean("Глава 2.3"), "Глава 2.3");
    }
    #[test]
    fn prevents_windows_devices_and_directory_escape() {
        assert_eq!(clean("NUL.txt"), "_NUL");
        assert_eq!(clean("COM1"), "_COM1");
        assert!(!clean("../demo").contains('/'));
        assert_eq!(clean(" .. "), "Sonora");
    }
}
