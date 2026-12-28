use lyra_core::{LyricLine, LyricWord};

pub fn parse(text: &str) -> Option<Vec<LyricLine>> {
    let mut offset_ms = 0_i64;
    let mut lines: Vec<(i64, Vec<Piece>)> = Vec::new();

    for line in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(ms) = parse_stamp(tag) {
                stamps.push(ms);
            } else if let Some(value) = tag.strip_prefix("offset:") {
                offset_ms = value.trim().parse().unwrap_or(0);
            } else if !stamps.is_empty() {
                break;
            }
            rest = after.trim_start();
        }
        let pieces = split_at_word_stamps(rest);
        lines.extend(stamps.into_iter().map(|ms| (ms, pieces.clone())));
    }

    if lines.is_empty() {
        return None;
    }
    lines.sort_by_key(|(ms, _)| *ms);
    let shift = |ms: i64| (ms - offset_ms).max(0).unsigned_abs();
    let shifted = lines.into_iter().map(|(ms, pieces)| {
        let (text, words) = join(&pieces, shift);
        LyricLine { time_ms: Some(shift(ms)), text, words }
    });
    Some(shifted.collect())
}

fn parse_stamp(tag: &str) -> Option<i64> {
    let (minutes, rest) = tag.trim().split_once(':')?;
    let (seconds, fraction) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(minutes) || !digits(seconds) || !(fraction.is_empty() || digits(fraction)) {
        return None;
    }
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    let minutes: i64 = minutes.parse().ok().filter(|m| *m < 10_000)?;
    let seconds: i64 = seconds.parse().ok().filter(|s| *s < 60)?;
    Some((minutes * 60 + seconds) * 1_000 + millis)
}

type Piece = (Option<i64>, String);

fn split_at_word_stamps(text: &str) -> Vec<Piece> {
    let mut pieces = vec![(None, String::new())];
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        push(&mut pieces, &rest[..open]);
        rest = &rest[open..];
        let stamp = rest.find('>').and_then(|close| Some((parse_stamp(&rest[1..close])?, close)));
        if let Some((ms, close)) = stamp {
            pieces.push((Some(ms), String::new()));
            rest = &rest[close + 1..];
        } else {
            push(&mut pieces, "<");
            rest = &rest[1..];
        }
    }
    push(&mut pieces, rest);
    pieces
}

fn push(pieces: &mut [Piece], text: &str) {
    if let Some((_, last)) = pieces.last_mut() {
        last.push_str(text);
    }
}

fn join(pieces: &[Piece], shift: impl Fn(i64) -> u64) -> (String, Vec<LyricWord>) {
    let mut text = String::new();
    let mut words: Vec<LyricWord> = Vec::new();
    let mut all_timed = true;
    for (stamp, piece) in pieces {
        if let (Some(word), Some(ms)) = (words.last_mut(), stamp) {
            word.end_ms = word.end_ms.or(Some(shift(*ms)));
        }
        let starts_apart = piece.starts_with(char::is_whitespace);
        if starts_apart && !text.is_empty() && !text.ends_with(' ') {
            text.push(' ');
            if let Some(word) = words.last_mut() {
                word.text.push(' ');
            }
        }
        let mut clean = piece.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            continue;
        }
        if piece.ends_with(char::is_whitespace) {
            clean.push(' ');
        }
        text.push_str(&clean);
        match stamp {
            Some(ms) => words.push(LyricWord { time_ms: shift(*ms), end_ms: None, text: clean }),
            None => all_timed = false,
        }
    }
    let kept = text.trim_end().len();
    if text.len() > kept {
        text.truncate(kept);
        if let Some(word) = words.last_mut() {
            word.text.truncate(word.text.trim_end().len());
        }
    }
    (text, if all_timed { words } else { Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Vec<(u64, String)> {
        parse(text)
            .expect("timed lines")
            .into_iter()
            .map(|line| (line.time_ms.expect("time"), line.text))
            .collect()
    }

    #[test]
    fn reads_stamps_of_every_precision() {
        let lines = parsed("[00:01]a\n[00:02.5]b\n[00:03.25]c\n[01:04.125]d\n[00:05:50]e");
        let times: Vec<_> = lines.iter().map(|(ms, _)| *ms).collect();
        assert_eq!(times, [1_000, 2_500, 3_250, 5_500, 64_125]);
    }

    #[test]
    fn repeats_lines_and_sorts_them() {
        let lines = parsed("[ar:Someone]\n[00:10.00][00:02.00]chorus\n[00:05.00]verse");
        assert_eq!(
            lines,
            [(2_000, "chorus".into()), (5_000, "verse".into()), (10_000, "chorus".into())]
        );
    }

    #[test]
    fn applies_the_offset() {
        assert_eq!(parsed("[offset:+500]\n[00:02.00]a")[0].0, 1_500);
        assert_eq!(parsed("[offset:-500]\n[00:02.00]a")[0].0, 2_500);
        assert_eq!(parsed("[offset:9000]\n[00:02.00]a")[0].0, 0);
    }

    #[test]
    fn reads_word_stamps_and_keeps_other_text() {
        let lines = parsed("[00:01.00] <00:01.00> I <00:01.50> <3 you\n[00:02.00][Chorus] hey");
        assert_eq!(lines[0].1, "I <3 you");
        assert_eq!(lines[1].1, "[Chorus] hey");

        let text = "[offset:100]\n[00:01.00]<00:01.00> I <00:01.50>lo<00:02.00>ve you <00:03.00>";
        let line = parse(text).expect("timed").remove(0);
        let word = |time_ms, end_ms, text: &str| LyricWord {
            time_ms,
            end_ms: Some(end_ms),
            text: text.into(),
        };
        assert_eq!(line.text, "I love you");
        assert_eq!(
            line.words,
            [word(900, 1_400, "I "), word(1_400, 1_900, "lo"), word(1_900, 2_900, "ve you")]
        );
        let partly = parse("[00:01.00]Oh <00:01.50>no").expect("timed").remove(0);
        assert_eq!((partly.text.as_str(), partly.words.len()), ("Oh no", 0));
    }

    #[test]
    fn keeps_empty_lines_as_pauses() {
        assert_eq!(parsed("[00:01.00]")[0], (1_000, String::new()));
    }

    #[test]
    fn rejects_text_without_stamps() {
        assert_eq!(parse("just\nwords"), None);
        assert_eq!(parse("[ti:Title]\n[Chorus]\nla la"), None);
        assert_eq!(parse(""), None);
    }
}
