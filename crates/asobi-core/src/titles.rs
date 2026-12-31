//! The order of titles.

/// What to sort a title by: without capitals, and numbers by their value, so that 2 comes before 10.
pub(crate) fn sort_key(title: &str) -> String {
    let title = title.to_lowercase();
    let mut key = String::with_capacity(title.len() + 4);
    let mut rest = title.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        key.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let digits = rest[..end].trim_start_matches('0');
        // The number of digits goes first: the longer number is the bigger one. The 0 keeps numbers where digits belong among other signs.
        key.push('0');
        key.push(char::from_u32(digits.len() as u32 + 1).unwrap_or(char::MAX));
        key.push_str(digits);
        rest = &rest[end..];
    }
    key.push_str(rest);
    key
}

#[cfg(test)]
mod tests {
    use super::sort_key;

    #[test]
    fn numbers_in_titles_count_by_their_value() {
        let sorted = [
            "!?", "7 days", "10 days", "Alpha", "beta", "Manga", "Manga 0", "Manga 1", "manga 2", "Manga 2 part 9", "Manga 2 part 10", "Manga 10",
            "Manga 100", "Manga X", "漫画 2", "漫画 10",
        ];
        let mut titles = sorted.to_vec();
        titles.reverse();
        titles.sort_by_cached_key(|t| sort_key(t));
        assert_eq!(titles, sorted);
        assert_eq!(sort_key("Manga 007"), sort_key("manga 7"));
        // A number longer than any integer.
        assert!(sort_key(&"9".repeat(40)) < sort_key(&"1".repeat(41)));
    }
}
