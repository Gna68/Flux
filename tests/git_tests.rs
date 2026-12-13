use std::{fs, path::Path, process::Command};

use flux::git::{parse_porcelain, query, GitStatus};
use tempfile::tempdir;

#[test]
fn parses_porcelain_output() {
    let root = Path::new("/repo");
    let raw = b"## main...origin/main [ahead 1]\0 M src/a.rs\0A  new.rs\0?? scratch/\0R  renamed.rs\0old.rs\0UU conflict.txt\0 D gone.txt\0!! ignored.log\0";
    let (branch, files) = parse_porcelain(root, raw);
    assert_eq!(branch.as_deref(), Some("main"));
    assert_eq!(files[&root.join("src/a.rs")], GitStatus::Modified);
    assert_eq!(files[&root.join("new.rs")], GitStatus::Added);
    assert_eq!(files[&root.join("scratch")], GitStatus::Untracked);
    assert_eq!(files[&root.join("renamed.rs")], GitStatus::Renamed);
    assert_eq!(files[&root.join("conflict.txt")], GitStatus::Conflicted);
    assert_eq!(files[&root.join("gone.txt")], GitStatus::Deleted);
    assert!(
        !files.contains_key(&root.join("old.rs")),
        "rename origin is not a file entry"
    );
    assert!(!files.contains_key(&root.join("ignored.log")));
}

#[test]
fn file_names_with_spaces_and_newlines_survive() {
    let root = Path::new("/repo");
    let (_, files) = parse_porcelain(root, b"?? a b.txt\0 M line\nbreak\0");
    assert_eq!(files[&root.join("a b.txt")], GitStatus::Untracked);
    assert_eq!(files[&root.join("line\nbreak")], GitStatus::Modified);
}

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .is_ok_and(|o| o.status.success())
}

#[test]
fn queries_a_real_repository() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    if !git(p, &["init", "-q"]) {
        eprintln!("git not available, skipping");
        return;
    }
    fs::write(p.join("tracked.txt"), "one").unwrap();
    fs::write(p.join("renamed-from.txt"), "keep").unwrap();
    fs::create_dir(p.join("sub")).unwrap();
    fs::write(p.join("sub/inner.txt"), "x").unwrap();
    assert!(git(p, &["add", "."]));
    assert!(git(p, &["commit", "-q", "-m", "init"]));

    fs::write(p.join("tracked.txt"), "two").unwrap();
    fs::write(p.join("untracked file.txt"), "u").unwrap();
    fs::write(p.join("sub/inner.txt"), "y").unwrap();
    fs::write(p.join("added.txt"), "a").unwrap();
    assert!(git(p, &["add", "added.txt"]));
    assert!(git(p, &["mv", "renamed-from.txt", "renamed-to.txt"]));

    let info = query(p).expect("inside a repository");
    assert!(info.branch.is_some());
    assert_eq!(info.status_for("tracked.txt"), Some(GitStatus::Modified));
    assert_eq!(
        info.status_for("untracked file.txt"),
        Some(GitStatus::Untracked)
    );
    assert_eq!(info.status_for("added.txt"), Some(GitStatus::Added));
    assert_eq!(info.status_for("renamed-to.txt"), Some(GitStatus::Renamed));
    assert_eq!(info.status_for("sub"), None);
    assert!(
        info.dir_has_changes("sub"),
        "directories show changes below them"
    );

    // Querying a subdirectory maps names relative to that directory.
    let sub = query(&p.join("sub")).unwrap();
    assert_eq!(sub.status_for("inner.txt"), Some(GitStatus::Modified));
}

#[test]
fn non_repository_returns_none() {
    let dir = tempdir().unwrap();
    // A temp dir is outside any repository unless /tmp itself is one; skip in that odd case.
    if query(dir.path()).is_some() {
        eprintln!("temp dir is inside a repository, skipping");
        return;
    }
    assert!(query(dir.path()).is_none());
}
