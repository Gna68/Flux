//! Directory listing, sorting and path helpers.

use std::{
    cmp::Ordering,
    fs, io,
    iter::Peekable,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    str::Chars,
    time::SystemTime,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Size,
    Modified,
}

impl SortKey {
    pub fn next(self) -> Self {
        match self {
            SortKey::Name => SortKey::Size,
            SortKey::Size => SortKey::Modified,
            SortKey::Modified => SortKey::Name,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::Size => "size",
            SortKey::Modified => "modified",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Display name (lossy UTF-8). Use `path` for filesystem access.
    pub name: String,
    pub path: PathBuf,
    /// True for directories and for symlinks that point at directories.
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
    pub executable: bool,
}

#[derive(Debug)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Entries that could not be inspected (e.g. vanished mid-scan).
    pub unreadable: usize,
}

/// Read and sort a directory. Fails as a whole only if the directory itself
/// cannot be read (permission denied, not found, ...).
pub fn read_dir(path: &Path, sort: SortKey, reverse: bool) -> io::Result<Listing> {
    let mut entries = Vec::new();
    let mut unreadable = 0;
    for item in fs::read_dir(path)? {
        let Ok(item) = item else {
            unreadable += 1;
            continue;
        };
        match build_entry(item.path()) {
            Some(entry) => entries.push(entry),
            None => unreadable += 1,
        }
    }
    sort_entries(&mut entries, sort, reverse);
    Ok(Listing {
        entries,
        unreadable,
    })
}

fn build_entry(path: PathBuf) -> Option<Entry> {
    let link_meta = fs::symlink_metadata(&path).ok()?;
    let is_symlink = link_meta.file_type().is_symlink();
    // For symlinks follow the link; a broken link is shown as a plain file.
    let meta = if is_symlink {
        fs::metadata(&path).ok()
    } else {
        Some(link_meta.clone())
    };
    let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
    let size = if is_dir {
        0
    } else {
        meta.as_ref().map_or(0, |m| m.len())
    };
    let executable = !is_dir
        && meta
            .as_ref()
            .is_some_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some(Entry {
        hidden: name.starts_with('.'),
        name,
        is_dir,
        is_symlink,
        size,
        modified: meta.as_ref().and_then(|m| m.modified().ok()),
        executable,
        path,
    })
}

/// Directories first, then by `key`. `reverse` flips the order within each group.
pub fn sort_entries(entries: &mut [Entry], key: SortKey, reverse: bool) {
    entries.sort_by(|a, b| {
        b.is_dir.cmp(&a.is_dir).then_with(|| {
            let ord = match key {
                SortKey::Name => name_cmp(a, b),
                SortKey::Size => b.size.cmp(&a.size).then_with(|| name_cmp(a, b)),
                SortKey::Modified => b.modified.cmp(&a.modified).then_with(|| name_cmp(a, b)),
            };
            if reverse {
                ord.reverse()
            } else {
                ord
            }
        })
    });
}

fn name_cmp(a: &Entry, b: &Entry) -> Ordering {
    natural_cmp(&a.name.to_lowercase(), &b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name))
}

/// Compare strings so that `file2` sorts before `file10`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na = take_digits(&mut ai);
                let nb = take_digits(&mut bi);
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

fn take_digits(it: &mut Peekable<Chars<'_>>) -> String {
    let mut out = String::new();
    while let Some(&c) = it.peek() {
        if c.is_ascii_digit() {
            out.push(c);
            it.next();
        } else {
            break;
        }
    }
    out
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// Replace the home directory prefix with `~`.
pub fn display_path(path: &Path) -> String {
    if let Some(home) = home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", rest.display())
            };
        }
    }
    path.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_ordering() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("file10", "file2"), Ordering::Greater);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Equal);
        assert_eq!(natural_cmp("abc", "abd"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
    }
}
