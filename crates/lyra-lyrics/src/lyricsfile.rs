use lyra_core::{LyricLine, LyricWord};
use serde::Deserialize;

const SHORTEST_PAUSE_MS: u64 = 4_000;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
    #[serde(default)]
    words: Vec<Word>,
}

#[derive(Deserialize)]
struct Word {
    text: String,
    start_ms: u64,
    end_ms: Option<u64>,
}

pub fn parse(text: &str) -> Option<Vec<LyricLine>> {
    let file: File = serde_saphyr::from_str(text)
        .inspect_err(|error| tracing::debug!(%error, "can't read a lyricsfile"))
        .ok()?;
    if file.lines.iter().all(|line| line.words.is_empty()) {
        return None;
    }
    let mut lines: Vec<LyricLine> = Vec::new();
    let starts: Vec<u64> = file.lines.iter().map(|line| line.start_ms).collect();
    for (index, line) in file.lines.into_iter().enumerate() {
        let end = line.end_ms.or(line.words.last().and_then(|word| word.end_ms));
        let words: Vec<_> = line
            .words
            .into_iter()
            .map(|word| LyricWord { time_ms: word.start_ms, end_ms: word.end_ms, text: word.text })
            .collect();
        let joined: String = words.iter().map(|word| word.text.as_str()).collect();
        let same = joined.split_whitespace().eq(line.text.split_whitespace());
        lines.push(LyricLine {
            time_ms: Some(line.start_ms),
            text: line.text.trim().to_owned(),
            words: if same { words } else { Vec::new() },
        });
        let next = starts.get(index + 1);
        if let (Some(end), Some(next)) = (end, next) {
            if next.saturating_sub(end) >= SHORTEST_PAUSE_MS {
                lines.push(LyricLine::new(Some(end), ""));
            }
        }
    }
    lines.sort_by_key(|line| line.time_ms);
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"
version: "1.0"
metadata:
  title: T
  duration_ms: 20000
lines:
- text: Isn't it
  start_ms: 1000
  end_ms: 2000
  words:
  - text: 'Isn''t '
    start_ms: 1000
    end_ms: 1400
  - text: it
    start_ms: 1400
    end_ms: 2000
- text: something else
  start_ms: 9000
  end_ms: 9500
  words:
  - text: wrong
    start_ms: 9000
    end_ms: 9500
plain: "Isn't it"
"#;

    #[test]
    fn reads_words_and_marks_long_pauses() {
        let lines = parse(FILE).expect("words");
        let times: Vec<_> = lines.iter().map(|l| (l.time_ms, l.text.as_str())).collect();
        assert_eq!(
            times,
            [(Some(1_000), "Isn't it"), (Some(2_000), ""), (Some(9_000), "something else")]
        );
        assert_eq!(lines[0].words[0].text, "Isn't ");
        assert_eq!(lines[0].words[1].end_ms, Some(2_000));
        assert!(lines[2].words.is_empty(), "words that do not match the line");
    }

    #[test]
    fn refuses_files_without_word_timing() {
        assert_eq!(parse("lines:\n- text: a\n  start_ms: 1\n  end_ms: 2"), None);
        assert_eq!(parse("instrumental: true"), None);
        assert_eq!(parse("{ not: [yaml"), None);
    }
}
