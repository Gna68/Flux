//! Case-insensitive substring filtering of directory entries.

use super::navigation::Entry;

/// Byte range of the first case-insensitive match of `query` in `name`.
pub fn find_match(name: &str, query: &str) -> Option<(usize, usize)> {
    if query.is_empty() {
        return None;
    }
    let wanted: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let chars: Vec<(usize, char)> = name.char_indices().collect();
    for start in 0..chars.len() {
        let mut matched = 0;
        let mut end = start;
        while end < chars.len() && matched < wanted.len() {
            let mut ok = true;
            for lower in chars[end].1.to_lowercase() {
                if matched < wanted.len() && wanted[matched] == lower {
                    matched += 1;
                } else {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
            end += 1;
        }
        if matched == wanted.len() {
            let from = chars[start].0;
            let to = chars.get(end).map_or(name.len(), |c| c.0);
            return Some((from, to));
        }
    }
    None
}

pub fn matches(name: &str, query: &str) -> bool {
    query.is_empty() || find_match(name, query).is_some()
}

/// Indices into `entries` that are visible given the hidden-file setting and filter.
pub fn filter_indices(entries: &[Entry], query: &str, show_hidden: bool) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| (show_hidden || !e.hidden) && matches(&e.name, query))
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_case_insensitively() {
        assert_eq!(find_match("README.md", "readme"), Some((0, 6)));
        assert_eq!(find_match("My Notes.TXT", "txt"), Some((9, 12)));
        assert_eq!(find_match("abc", "x"), None);
        assert_eq!(find_match("abc", ""), None);
    }

    #[test]
    fn handles_unicode() {
        assert_eq!(find_match("Éclair.txt", "éclair"), Some((0, 7)));
    }
}
