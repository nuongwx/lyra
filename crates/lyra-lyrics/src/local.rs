use std::{io::ErrorKind, path::PathBuf};

use async_trait::async_trait;
use lyra_core::{Error, Lyrics, LyricsProvider, Result, Track};

use crate::lrc;

pub struct LocalFiles {
    dir: PathBuf,
}

impl LocalFiles {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

fn file_stem(track: &Track) -> String {
    format!("{} - {}", track.artist.trim(), track.title.trim())
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect()
}

#[async_trait]
impl LyricsProvider for LocalFiles {
    fn id(&self) -> &'static str {
        "local"
    }

    fn is_local(&self) -> bool {
        true
    }

    async fn fetch(&self, track: &Track) -> Result<Option<Lyrics>> {
        let stem = file_stem(track);
        for extension in ["lrc", "txt"] {
            let path = self.dir.join(format!("{stem}.{extension}"));
            let text = match tokio::fs::read_to_string(&path).await {
                Ok(text) => text,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(Error::Provider(format!("{}: {error}", path.display())));
                }
            };
            if text.trim().is_empty() {
                continue;
            }
            return Ok(Some(match lrc::parse(&text) {
                Some(lines) => Lyrics::synced(self.id(), lines),
                None => Lyrics::plain(self.id(), &text),
            }));
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str) -> Track {
        Track {
            title: title.into(),
            artist: "AC/DC".into(),
            album: String::new(),
            duration_ms: None,
        }
    }

    #[tokio::test]
    async fn finds_synced_and_plain_files() {
        let dir = tempfile::tempdir().expect("dir");
        std::fs::write(dir.path().join("AC_DC - T.N.T..lrc"), "[00:01.00]oi").expect("write");
        std::fs::write(dir.path().join("AC_DC - Plain.txt"), "words").expect("write");
        let files = LocalFiles::new(dir.path().into());
        let synced = files.fetch(&track("T.N.T.")).await.expect("ok").expect("found");
        assert!(synced.synced);
        let plain = files.fetch(&track("Plain")).await.expect("ok").expect("found");
        assert!(!plain.synced);
        assert_eq!(files.fetch(&track("Missing")).await.expect("ok"), None);
    }
}
