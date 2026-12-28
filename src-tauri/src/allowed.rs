use std::{collections::BTreeSet, io::ErrorKind, path::PathBuf};

use crate::library;

const MAX_SHOWN_CHARS: usize = 300;

#[derive(Debug)]
pub struct Allowed {
    path: PathBuf,
    targets: BTreeSet<String>,
    unreadable: Option<String>,
}

impl Allowed {
    pub fn load(path: PathBuf) -> Self {
        let (targets, unreadable) = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(targets) => (targets, None),
                Err(error) => (BTreeSet::new(), Some(error.to_string())),
            },
            Err(error) if error.kind() == ErrorKind::NotFound => (BTreeSet::new(), None),
            Err(error) => (BTreeSet::new(), Some(error.to_string())),
        };
        if let Some(problem) = &unreadable {
            tracing::error!(problem, "can't use {}", path.display());
        }
        Self { path, targets, unreadable }
    }

    pub fn has(&self, target: &str) -> bool {
        self.targets.contains(target)
    }

    pub fn add(&mut self, target: &str) -> Result<(), String> {
        if let Some(problem) = &self.unreadable {
            return Err(format!("Mistake in {}: {problem}", self.path.display()));
        }
        self.targets.insert(target.to_owned());
        serde_json::to_string_pretty(&self.targets)
            .map_err(std::io::Error::from)
            .and_then(|text| library::replace(&self.path, &text))
            .map_err(|error| format!("Can’t remember that: {error}"))
    }
}

pub fn shown(target: &str) -> String {
    let mut text = String::new();
    for c in target.chars() {
        let hidden = c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}')
            || matches!(c, '\u{2060}'..='\u{2069}' | '\u{feff}');
        if hidden {
            text.extend(c.escape_unicode());
        } else {
            text.push(c);
        }
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= MAX_SHOWN_CHARS {
        return text;
    }
    let half = MAX_SHOWN_CHARS / 2;
    let part = |chars: &[char]| chars.iter().collect::<String>();
    format!("{} … {}", part(&chars[..half]), part(&chars[chars.len() - half..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_exactly_what_was_allowed() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("allowed.json");
        let mut allowed = Allowed::load(path.clone());
        assert!(!allowed.has("D:/Music"));
        allowed.add("D:/Music").expect("saved");
        let allowed = Allowed::load(path);
        assert!(allowed.has("D:/Music"));
        assert!(!allowed.has("D:/Music/run.exe") && !allowed.has("D:/"));
    }

    #[test]
    fn a_broken_file_allows_nothing_and_stays_as_it_is() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("allowed.json");
        std::fs::write(&path, "[oops").expect("write");
        let mut allowed = Allowed::load(path.clone());
        assert!(!allowed.has("D:/Music"));
        assert!(allowed.add("D:/Music").is_err());
        assert_eq!(std::fs::read_to_string(path).expect("read"), "[oops");
    }

    #[test]
    fn shows_what_a_target_hides() {
        assert_eq!(shown("D:/Của tôi/夜.mp3"), "D:/Của tôi/夜.mp3");
        assert_eq!(shown("a\n\nb"), "a\\u{a}\\u{a}b");
        assert_eq!(shown("song\u{202e}3pm.exe"), "song\\u{202e}3pm.exe");
        let long = shown(&format!("https://a.example/{}/end.exe", "x".repeat(5_000)));
        assert!(long.chars().count() < 310 && long.starts_with("https://a.example/"));
        assert!(long.ends_with("/end.exe"), "{long}");
    }
}
