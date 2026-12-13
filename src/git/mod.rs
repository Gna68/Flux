//! Git status via the `git` CLI.
//!
//! Arguments are always passed as separate argv entries (never through a
//! shell), so file names cannot inject commands. Queries run on a worker
//! thread so navigation is never blocked by a slow `git status`.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::Sender,
    thread,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

impl GitStatus {
    pub fn symbol(self) -> char {
        match self {
            GitStatus::Modified => 'M',
            GitStatus::Added => 'A',
            GitStatus::Deleted => 'D',
            GitStatus::Renamed => 'R',
            GitStatus::Untracked => '?',
            GitStatus::Conflicted => 'U',
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitInfo {
    pub root: PathBuf,
    /// Canonical path of the directory the query was made for.
    pub cwd: PathBuf,
    pub branch: Option<String>,
    files: HashMap<PathBuf, GitStatus>,
    dirty_dirs: HashSet<PathBuf>,
}

impl GitInfo {
    pub fn new(
        root: PathBuf,
        cwd: PathBuf,
        branch: Option<String>,
        files: HashMap<PathBuf, GitStatus>,
    ) -> Self {
        let mut dirty_dirs = HashSet::new();
        for path in files.keys() {
            for ancestor in path.ancestors().skip(1) {
                if !ancestor.starts_with(&root) || !dirty_dirs.insert(ancestor.to_path_buf()) {
                    break;
                }
            }
        }
        Self {
            root,
            cwd,
            branch,
            files,
            dirty_dirs,
        }
    }

    /// Status of the entry `name` inside `cwd`.
    pub fn status_for(&self, name: &str) -> Option<GitStatus> {
        self.files.get(&self.cwd.join(name)).copied()
    }

    /// True if a directory in `cwd` contains changes somewhere below it.
    pub fn dir_has_changes(&self, name: &str) -> bool {
        self.dirty_dirs.contains(&self.cwd.join(name))
    }
}

/// Result sent back from the worker thread.
#[derive(Debug)]
pub struct GitMsg {
    /// The directory the request was made for (as the app knows it).
    pub cwd: PathBuf,
    /// `None` when `cwd` is not inside a git repository (or git is missing).
    pub info: Option<GitInfo>,
}

pub fn spawn_query(cwd: PathBuf, tx: Sender<GitMsg>) {
    thread::spawn(move || {
        let info = query(&cwd);
        let _ = tx.send(GitMsg { cwd, info });
    });
}

fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// Blocking query. Prefer [`spawn_query`] from the UI.
pub fn query(cwd: &Path) -> Option<GitInfo> {
    let canonical = fs::canonicalize(cwd).ok()?;
    let top = git(&canonical)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let root_bytes = top.stdout.strip_suffix(b"\n").unwrap_or(&top.stdout);
    let root = fs::canonicalize(Path::new(OsStr::from_bytes(root_bytes))).ok()?;

    let status = git(&root)
        .args([
            "status",
            "--porcelain=v1",
            "-z",
            "-b",
            "--untracked-files=normal",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let (branch, files) = parse_porcelain(&root, &status.stdout);
    Some(GitInfo::new(root, canonical, branch, files))
}

/// Parse `git status --porcelain=v1 -z -b` output. Paths are relative to the
/// repository root and are joined onto `root`.
pub fn parse_porcelain(root: &Path, raw: &[u8]) -> (Option<String>, HashMap<PathBuf, GitStatus>) {
    let mut branch = None;
    let mut files = HashMap::new();
    let mut records = raw.split(|b| *b == 0);
    while let Some(record) = records.next() {
        if record.is_empty() {
            continue;
        }
        if let Some(head) = record.strip_prefix(b"## ") {
            branch = parse_branch(&String::from_utf8_lossy(head));
            continue;
        }
        if record.len() < 4 {
            continue;
        }
        let (x, y) = (record[0], record[1]);
        // Renames/copies are followed by one extra record: the original path.
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            records.next();
        }
        let Some(status) = classify(x, y) else {
            continue;
        };
        let mut path = &record[3..];
        while path.len() > 1 && path.ends_with(b"/") {
            path = &path[..path.len() - 1];
        }
        files.insert(root.join(OsStr::from_bytes(path)), status);
    }
    (branch, files)
}

fn parse_branch(head: &str) -> Option<String> {
    if let Some(name) = head.strip_prefix("No commits yet on ") {
        return Some(name.to_string());
    }
    if head.starts_with("HEAD (no branch)") {
        return Some("detached".to_string());
    }
    let name = head.split("...").next()?.split(' ').next()?;
    (!name.is_empty()).then(|| name.to_string())
}

fn classify(x: u8, y: u8) -> Option<GitStatus> {
    match (x, y) {
        (b'?', b'?') => Some(GitStatus::Untracked),
        (b'!', b'!') => None,
        (b'U', _) | (_, b'U') | (b'A', b'A') | (b'D', b'D') => Some(GitStatus::Conflicted),
        (b'R', _) | (_, b'R') | (b'C', _) | (_, b'C') => Some(GitStatus::Renamed),
        (b'A', _) | (_, b'A') => Some(GitStatus::Added),
        (b'D', _) | (_, b'D') => Some(GitStatus::Deleted),
        (b'M', _) | (_, b'M') | (b'T', _) | (_, b'T') => Some(GitStatus::Modified),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_parsing() {
        assert_eq!(
            parse_branch("main...origin/main [ahead 1]").as_deref(),
            Some("main")
        );
        assert_eq!(parse_branch("feature/x").as_deref(), Some("feature/x"));
        assert_eq!(
            parse_branch("No commits yet on master").as_deref(),
            Some("master")
        );
        assert_eq!(
            parse_branch("HEAD (no branch)").as_deref(),
            Some("detached")
        );
    }
}
