//! What a chapter's name says, for sources that don't give its number.

/// The chapter's number, or -1.
pub fn number(name: &str, title: &str) -> f64 {
    let name = name.to_lowercase().replace(&title.to_lowercase(), " ").replace(',', ".");
    // "Vol. 2 Ch. 15.5": the number after "ch" counts, else the first one that isn't a volume's or a season's.
    let mut first = -1.0;
    let bytes = name.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let start = at;
        let mut dot = false;
        while at < bytes.len() && (bytes[at].is_ascii_digit() || (!dot && bytes[at] == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit))) {
            dot |= bytes[at] == b'.';
            at += 1;
        }
        let Ok(mut number) = name[start..at].parse::<f64>() else { continue };
        // "10a" comes after 10 and before 11.
        if let Some(letter) = bytes.get(at).filter(|b| b.is_ascii_lowercase() && !bytes.get(at + 1).is_some_and(u8::is_ascii_alphabetic)) {
            if !dot {
                number += f64::from((letter - b'a' + 1).min(9)) / 10.0;
            }
        }
        let before = name[..start].trim_end_matches([' ', '.', ':', '#', '-', '_', '(']);
        let word = &before[before.rfind(|c: char| !c.is_alphabetic()).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8))..];
        if matches!(word, "ch" | "chapter" | "chap" | "episode" | "ep" | "capitulo" | "capítulo" | "chapitre" | "cap") {
            return number;
        }
        if first < 0.0 && !matches!(word, "vol" | "volume" | "v" | "season" | "s" | "part") {
            first = number;
        }
    }
    first
}

/// Without the manga's title in front, which many sources repeat, and without loose signs at the ends. As in Mihon: an extension may
/// read its chapter's number back out of the name ("1 - " for a chapter without a title), so what it gets must look the same.
pub fn short(name: &str, title: &str) -> String {
    let name = name.trim();
    let rest = name.strip_prefix(title.trim()).unwrap_or(name);
    let rest = rest.trim_matches(|c: char| c.is_whitespace() || "-_,:–".contains(c));
    if rest.is_empty() { name } else { rest }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        for (name, expected) in [
            ("Chapter 12", 12.0),
            ("Vol. 2 Ch. 15.5: The 3 Kings", 15.5),
            ("Vol.4 Ch.004", 4.0),
            ("Season 2 Episode 7", 7.0),
            ("[10話]", 10.0),
            ("第12話", 12.0),
            ("Title 100 - 7", 7.0),
            ("ch 10a", 10.1),
            ("Prologue", -1.0),
            ("Volume 3", -1.0),
            ("Capítulo 8,5", 8.5),
            ("12.", 12.0),
            ("", -1.0),
        ] {
            assert_eq!(number(name, "Title 100"), expected, "{name}");
        }
    }

    #[test]
    fn names() {
        assert_eq!(short(" Title - Chapter 3 ", "Title"), "Chapter 3");
        assert_eq!(short("Title", "Title"), "Title");
        assert_eq!(short("Chapter 3", "Title"), "Chapter 3");
        assert_eq!(short("1 - ", "Title"), "1");
        assert_eq!(short("1 - The start", "Title"), "1 - The start");
        assert_eq!(short(" - ", "Title"), "-");
    }
}
