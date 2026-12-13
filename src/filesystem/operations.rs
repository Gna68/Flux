//! Filesystem mutations. Rules enforced everywhere in this module:
//!
//! * nothing is ever overwritten silently (destinations are created with
//!   `create_new` / checked with `symlink_metadata` first),
//! * symlinks are never followed when copying or deleting,
//! * a directory cannot be copied or moved into itself,
//! * the filesystem root and the home directory cannot be deleted.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use thiserror::Error;

use super::navigation::home_dir;

/// `EXDEV`: rename across filesystems.
const EXDEV: i32 = 18;

#[derive(Debug, Error)]
pub enum OpError {
    #[error("'{0}' already exists")]
    Exists(String),
    #[error("invalid name: {0}")]
    InvalidName(&'static str),
    #[error("{0}")]
    Refused(String),
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
}

pub type OpResult<T> = Result<T, OpError>;

/// Outcome of a batch operation. Failures never abort the rest of the batch.
#[derive(Debug, Default)]
pub struct Report {
    /// Resulting paths of the items that succeeded.
    pub done: Vec<PathBuf>,
    /// `(item name, reason)` for each failure.
    pub failed: Vec<(String, String)>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.failed.is_empty()
    }
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn ctx<T>(result: io::Result<T>, path: &Path) -> OpResult<T> {
    result.map_err(|source| OpError::Io {
        context: display_name(path),
        source,
    })
}

/// True if anything (including a broken symlink) exists at `path`.
pub fn exists_nofollow(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub fn validate_name(name: &str) -> OpResult<()> {
    if name.trim().is_empty() {
        Err(OpError::InvalidName("name is empty"))
    } else if name == "." || name == ".." {
        Err(OpError::InvalidName("'.' and '..' are reserved"))
    } else if name.contains('/') {
        Err(OpError::InvalidName("names cannot contain '/'"))
    } else if name.contains('\0') {
        Err(OpError::InvalidName("names cannot contain NUL"))
    } else if name.len() > 255 {
        Err(OpError::InvalidName("name is longer than 255 bytes"))
    } else {
        Ok(())
    }
}

fn create_err(err: io::Error, name: &str, path: &Path) -> OpError {
    if err.kind() == io::ErrorKind::AlreadyExists {
        OpError::Exists(name.to_string())
    } else {
        OpError::Io {
            context: display_name(path),
            source: err,
        }
    }
}

pub fn create_file(dir: &Path, name: &str) -> OpResult<PathBuf> {
    validate_name(name)?;
    let path = dir.join(name);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| create_err(e, name, &path))?;
    Ok(path)
}

pub fn create_dir(dir: &Path, name: &str) -> OpResult<PathBuf> {
    validate_name(name)?;
    let path = dir.join(name);
    fs::create_dir(&path).map_err(|e| create_err(e, name, &path))?;
    Ok(path)
}

pub fn rename(from: &Path, new_name: &str) -> OpResult<PathBuf> {
    validate_name(new_name)?;
    let to = from.with_file_name(new_name);
    if to == from {
        return Err(OpError::Refused("name unchanged".into()));
    }
    if exists_nofollow(&to) {
        return Err(OpError::Exists(new_name.to_string()));
    }
    ctx(fs::rename(from, &to), from)?;
    Ok(to)
}

/// `name copy`, `name copy 2`, ... (extension preserved) that does not exist in `dir`.
pub fn unique_name(dir: &Path, name: &OsStr) -> OsString {
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or(name);
    let ext = path.extension();
    let mut i = 1;
    loop {
        let mut candidate = OsString::from(stem);
        if i == 1 {
            candidate.push(" copy");
        } else {
            candidate.push(format!(" copy {i}"));
        }
        if let Some(ext) = ext {
            candidate.push(".");
            candidate.push(ext);
        }
        if !exists_nofollow(&dir.join(&candidate)) {
            return candidate;
        }
        i += 1;
    }
}

fn same_location(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn ensure_not_into_self(src: &Path, dst_dir: &Path) -> OpResult<()> {
    let is_real_dir = fs::symlink_metadata(src).is_ok_and(|m| m.is_dir());
    if !is_real_dir {
        return Ok(());
    }
    let src = ctx(fs::canonicalize(src), src)?;
    let dst = ctx(fs::canonicalize(dst_dir), dst_dir)?;
    if dst.starts_with(&src) {
        return Err(OpError::Refused(format!(
            "cannot place directory '{}' inside itself",
            display_name(&src)
        )));
    }
    Ok(())
}

fn dest_path(src: &Path, dst_dir: &Path) -> OpResult<PathBuf> {
    let name = src
        .file_name()
        .ok_or_else(|| OpError::Refused("path has no file name".into()))?;
    Ok(dst_dir.join(name))
}

/// Copy `src` into `dst_dir`. When `src` already lives in `dst_dir` a unique
/// "name copy" name is chosen; any other existing destination is an error.
pub fn copy_path(src: &Path, dst_dir: &Path) -> OpResult<PathBuf> {
    let mut dst = dest_path(src, dst_dir)?;
    if src.parent().is_some_and(|p| same_location(p, dst_dir)) {
        dst = dst_dir.join(unique_name(dst_dir, dst.file_name().unwrap_or_default()));
    }
    if exists_nofollow(&dst) {
        return Err(OpError::Exists(display_name(&dst)));
    }
    let meta = ctx(fs::symlink_metadata(src), src)?;
    let ft = meta.file_type();
    if ft.is_dir() {
        ensure_not_into_self(src, dst_dir)?;
        copy_dir(src, &dst)?;
    } else if ft.is_symlink() {
        copy_symlink(src, &dst)?;
    } else if ft.is_file() {
        copy_file(src, &dst)?;
    } else {
        return Err(OpError::Refused(format!(
            "{}: unsupported file type (socket, fifo or device)",
            display_name(src)
        )));
    }
    Ok(dst)
}

fn copy_file(src: &Path, dst: &Path) -> OpResult<()> {
    let mut input = ctx(File::open(src), src)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dst)
        .map_err(|e| create_err(e, &display_name(dst), dst))?;
    let result = io::copy(&mut input, &mut output).and_then(|_| {
        let perms = input.metadata()?.permissions();
        output.set_permissions(perms)
    });
    if let Err(err) = result {
        drop(output);
        let _ = fs::remove_file(dst); // we created it, remove the partial copy
        return ctx(Err(err), src);
    }
    Ok(())
}

fn copy_symlink(src: &Path, dst: &Path) -> OpResult<()> {
    let target = ctx(fs::read_link(src), src)?;
    ctx(std::os::unix::fs::symlink(target, dst), dst)
}

fn copy_dir(src: &Path, dst: &Path) -> OpResult<()> {
    let meta = ctx(fs::symlink_metadata(src), src)?;
    ctx(fs::create_dir(dst), dst)?;
    for entry in ctx(fs::read_dir(src), src)? {
        let entry = ctx(entry, src)?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let ft = ctx(entry.file_type(), &from)?;
        if ft.is_dir() {
            copy_dir(&from, &to)?;
        } else if ft.is_symlink() {
            copy_symlink(&from, &to)?;
        } else if ft.is_file() {
            copy_file(&from, &to)?;
        } else {
            return Err(OpError::Refused(format!(
                "{}: unsupported file type (socket, fifo or device)",
                display_name(&from)
            )));
        }
    }
    // Permissions last, so read-only source directories can still be filled.
    ctx(fs::set_permissions(dst, meta.permissions()), dst)
}

/// Move `src` into `dst_dir`, falling back to copy + delete across filesystems.
pub fn move_path(src: &Path, dst_dir: &Path) -> OpResult<PathBuf> {
    let dst = dest_path(src, dst_dir)?;
    if src.parent().is_some_and(|p| same_location(p, dst_dir)) {
        return Err(OpError::Refused(
            "source and destination are the same directory".into(),
        ));
    }
    if exists_nofollow(&dst) {
        return Err(OpError::Exists(display_name(&dst)));
    }
    ensure_not_into_self(src, dst_dir)?;
    match fs::rename(src, &dst) {
        Ok(()) => Ok(dst),
        Err(err) if err.raw_os_error() == Some(EXDEV) => {
            let copied = copy_path(src, dst_dir)?;
            remove_path(src)?;
            Ok(copied)
        }
        Err(err) => ctx(Err(err), src),
    }
}

/// Refuse paths that must never be deleted recursively.
pub fn check_deletable(path: &Path) -> OpResult<()> {
    let meta = ctx(fs::symlink_metadata(path), path)?;
    if !meta.is_dir() {
        return Ok(()); // files and symlinks (the link itself) are fine
    }
    let canonical = ctx(fs::canonicalize(path), path)?;
    if canonical.parent().is_none() {
        return Err(OpError::Refused(
            "refusing to delete the filesystem root".into(),
        ));
    }
    if let Some(home) = home_dir() {
        if fs::canonicalize(home).is_ok_and(|h| h == canonical) {
            return Err(OpError::Refused(
                "refusing to delete your home directory".into(),
            ));
        }
    }
    Ok(())
}

/// Delete a file, a symlink (never its target) or a directory tree.
pub fn remove_path(path: &Path) -> OpResult<()> {
    check_deletable(path)?;
    let meta = ctx(fs::symlink_metadata(path), path)?;
    if meta.is_dir() {
        ctx(fs::remove_dir_all(path), path)
    } else {
        ctx(fs::remove_file(path), path)
    }
}

#[derive(Debug, Clone)]
pub struct DeleteInfo {
    pub name: String,
    pub is_dir: bool,
    /// Items inside a directory (not counting the directory itself).
    pub items: usize,
    /// True if counting stopped at the cap.
    pub capped: bool,
}

/// Describe what deleting `path` would remove. Symlinks are not followed.
pub fn describe_for_delete(path: &Path, cap: usize) -> DeleteInfo {
    let is_dir = fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
    let mut items = 0;
    let mut capped = false;
    if is_dir {
        let mut stack = vec![path.to_path_buf()];
        'walk: while let Some(dir) = stack.pop() {
            let Ok(read) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                items += 1;
                if items >= cap {
                    capped = true;
                    break 'walk;
                }
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push(entry.path());
                }
            }
        }
    }
    DeleteInfo {
        name: display_name(path),
        is_dir,
        items,
        capped,
    }
}

fn run_batch(paths: &[PathBuf], mut op: impl FnMut(&Path) -> OpResult<PathBuf>) -> Report {
    let mut report = Report::default();
    for path in paths {
        match op(path) {
            Ok(done) => report.done.push(done),
            Err(err) => report.failed.push((display_name(path), err.to_string())),
        }
    }
    report
}

pub fn copy_many(srcs: &[PathBuf], dst_dir: &Path) -> Report {
    run_batch(srcs, |p| copy_path(p, dst_dir))
}

pub fn move_many(srcs: &[PathBuf], dst_dir: &Path) -> Report {
    run_batch(srcs, |p| move_path(p, dst_dir))
}

pub fn delete_many(paths: &[PathBuf]) -> Report {
    run_batch(paths, |p| remove_path(p).map(|()| p.to_path_buf()))
}
