//! Width-aware text helpers. Terminal cells, not bytes or chars, decide layout.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Replace control characters so file names cannot inject escape sequences.
pub fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// Cut `s` to at most `max` cells, ending with `…` when something was removed.
pub fn truncate_right(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > max - 1 {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out
}

/// Keep the tail of `s` (useful for paths), prefixed with `…` when cut.
pub fn truncate_left(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut tail: Vec<char> = Vec::new();
    let mut used = 0;
    for c in s.chars().rev() {
        let w = UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w > max - 1 {
            break;
        }
        tail.push(c);
        used += w;
    }
    tail.reverse();
    format!("…{}", tail.into_iter().collect::<String>())
}

pub fn pad_right(s: &str, target: usize) -> String {
    let w = width(s);
    format!("{s}{}", " ".repeat(target.saturating_sub(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation() {
        assert_eq!(truncate_right("abcdef", 4), "abc…");
        assert_eq!(truncate_right("abc", 4), "abc");
        assert_eq!(truncate_left("/a/b/c/d", 4), "…c/d");
        assert_eq!(truncate_right("日本語テキスト", 7), "日本語…");
    }

    #[test]
    fn sanitizing() {
        assert_eq!(sanitize("a\x1bb\n"), "a?b?");
    }
}
