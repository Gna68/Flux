//! Bulk rename: plan, validate, then apply.
//!
//! * With a non-empty `find`, every literal occurrence of it in each name is
//!   replaced by `replace`.
//! * With an empty `find`, `replace` becomes the whole new name.
//!
//! `replace` understands `{n}` (1-based counter), `{n:3}` (zero-padded),
//! `{name}` (name without extension) and `{ext}` (extension without dot).

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use super::operations::{display_name, exists_nofollow, validate_name, Report};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemStatus {
    Unchanged,
    Ready,
    Invalid(String),
    Conflict(String),
}

#[derive(Debug, Clone)]
pub struct RenameItem {
    pub from: PathBuf,
    pub old_name: String,
    pub new_name: String,
    pub status: ItemStatus,
}

pub fn plan(paths: &[PathBuf], find: &str, replace: &str) -> Vec<RenameItem> {
    let mut items: Vec<RenameItem> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let old_name = display_name(path);
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let ext = path
                .extension()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let new_name = if find.is_empty() && replace.is_empty() {
                old_name.clone()
            } else {
                let expanded = expand(replace, i + 1, &stem, &ext);
                if find.is_empty() {
                    expanded
                } else {
                    old_name.replace(find, &expanded)
                }
            };
            let status = if new_name == old_name {
                ItemStatus::Unchanged
            } else {
                match validate_name(&new_name) {
                    Ok(()) => ItemStatus::Ready,
                    Err(e) => ItemStatus::Invalid(e.to_string()),
                }
            };
            RenameItem {
                from: path.clone(),
                old_name,
                new_name,
                status,
            }
        })
        .collect();

    // Collisions: duplicate targets within the batch, or targets that already
    // exist on disk (including another selected file; chains/swaps are not supported).
    let mut counts: HashMap<(PathBuf, String), usize> = HashMap::new();
    for item in &items {
        *counts.entry(key(item)).or_default() += 1;
    }
    for item in &mut items {
        if item.status != ItemStatus::Ready {
            continue;
        }
        if counts[&key(item)] > 1 {
            item.status = ItemStatus::Conflict("same target name as another item".into());
        } else if exists_nofollow(&item.from.with_file_name(&item.new_name)) {
            item.status = ItemStatus::Conflict("a file with that name already exists".into());
        }
    }
    items
}

fn key(item: &RenameItem) -> (PathBuf, String) {
    (
        item.from
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default(),
        item.new_name.clone(),
    )
}

/// Number of items that are invalid or colliding.
pub fn error_count(items: &[RenameItem]) -> usize {
    items
        .iter()
        .filter(|i| matches!(i.status, ItemStatus::Invalid(_) | ItemStatus::Conflict(_)))
        .count()
}

/// Number of items that would actually be renamed.
pub fn change_count(items: &[RenameItem]) -> usize {
    items
        .iter()
        .filter(|i| i.status == ItemStatus::Ready)
        .count()
}

/// Apply every `Ready` item. Each failure is reported individually; nothing is overwritten.
pub fn apply(items: &[RenameItem]) -> Report {
    let mut report = Report::default();
    for item in items.iter().filter(|i| i.status == ItemStatus::Ready) {
        let to = item.from.with_file_name(&item.new_name);
        if exists_nofollow(&to) {
            report
                .failed
                .push((item.old_name.clone(), "target appeared meanwhile".into()));
            continue;
        }
        match fs::rename(&item.from, &to) {
            Ok(()) => report.done.push(to),
            Err(err) => report.failed.push((item.old_name.clone(), err.to_string())),
        }
    }
    report
}

fn expand(template: &str, n: usize, stem: &str, ext: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let token = &after[..close];
        match token {
            "n" => out.push_str(&n.to_string()),
            "name" => out.push_str(stem),
            "ext" => out.push_str(ext),
            t if t.starts_with("n:") && t[2..].parse::<usize>().is_ok() => {
                let width = t[2..].parse::<usize>().unwrap_or(0).min(12);
                out.push_str(&format!("{n:0width$}"));
            }
            _ => {
                out.push('{');
                out.push_str(token);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens() {
        assert_eq!(expand("img_{n:3}.{ext}", 7, "a", "png"), "img_007.png");
        assert_eq!(expand("{name}-{n}", 2, "doc", "txt"), "doc-2");
        assert_eq!(expand("{unknown}{", 1, "", ""), "{unknown}{");
    }
}
