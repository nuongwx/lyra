const NOISE_WORDS: &[&str] = &[
    "bonus",
    "deluxe",
    "edit",
    "explicit",
    "feat",
    "featuring",
    "ft",
    "live",
    "mono",
    "remaster",
    "remastered",
    "stereo",
    "version",
];

pub fn fold(text: &str) -> String {
    words(text).collect::<Vec<_>>().join(" ")
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(|word| word.replace('\'', "").to_lowercase())
        .filter(|word| !word.is_empty())
}

fn is_noise(text: &str) -> bool {
    words(text).any(|word| NOISE_WORDS.contains(&word.as_str()))
}

pub fn clean_title(title: &str) -> String {
    let mut kept = String::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let close = if rest[open..].starts_with('(') { ')' } else { ']' };
        let Some(len) = rest[open..].find(close) else { break };
        let end = open + len + close.len_utf8();
        kept.push_str(&rest[..open]);
        if !is_noise(&rest[open..end]) {
            kept.push_str(&rest[open..end]);
        }
        rest = &rest[end..];
    }
    kept.push_str(rest);

    let mut parts = kept.split(" - ");
    let mut cleaned = parts.next().unwrap_or_default().to_owned();
    for part in parts.filter(|part| !is_noise(part)) {
        cleaned.push_str(" - ");
        cleaned.push_str(part);
    }

    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        title.trim().to_owned()
    } else {
        cleaned
    }
}

pub fn primary_artist(artist: &str) -> &str {
    let end = [",", ";", " & ", " feat", " ft.", " x "]
        .iter()
        .filter_map(|separator| artist.find(separator))
        .min()
        .unwrap_or(artist.len());
    match artist[..end].trim() {
        "" => artist.trim(),
        first => first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_ignores_case_and_punctuation() {
        assert_eq!(fold("Don't Stop -- Me, NOW!"), "dont stop me now");
        assert_eq!(fold("Sơn Tùng M-TP"), "sơn tùng m tp");
    }

    #[test]
    fn clean_title_drops_noise() {
        assert_eq!(clean_title("Heroes - 2017 Remaster"), "Heroes");
        assert_eq!(clean_title("Stay (feat. Justin Bieber)"), "Stay");
        assert_eq!(clean_title("Song [Deluxe Edition] (Live) - Mono"), "Song");
    }

    #[test]
    fn clean_title_keeps_real_words() {
        assert_eq!(clean_title("(Sittin' On) The Dock"), "(Sittin' On) The Dock");
        assert_eq!(clean_title("Defeat (Undelivered)"), "Defeat (Undelivered)");
        assert_eq!(clean_title("One - Two"), "One - Two");
        assert_eq!(clean_title("(Live)"), "(Live)");
        assert_eq!(clean_title("Broken (bracket"), "Broken (bracket");
    }

    #[test]
    fn primary_artist_takes_the_first_credit() {
        assert_eq!(primary_artist("Queen, David Bowie"), "Queen");
        assert_eq!(primary_artist("Simon & Garfunkel"), "Simon");
        assert_eq!(primary_artist("Adele"), "Adele");
    }
}
