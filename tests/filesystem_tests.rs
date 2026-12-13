use std::{
    ffi::OsStr,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

use flux::filesystem::{
    bulk::{self, ItemStatus},
    navigation::{self, SortKey},
    operations::{self, OpError},
    preview::{self, Body, MAX_PREVIEW_BYTES, MAX_PREVIEW_LINES},
    search,
};
use tempfile::tempdir;

fn names(dir: &Path, sort: SortKey, reverse: bool) -> Vec<String> {
    navigation::read_dir(dir, sort, reverse)
        .unwrap()
        .entries
        .into_iter()
        .map(|e| e.name)
        .collect()
}

// ---- navigation -----------------------------------------------------------------

#[test]
fn lists_directories_first_with_natural_order() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    for f in ["file10", "file2", "File1", ".hidden"] {
        fs::write(p.join(f), "").unwrap();
    }
    fs::create_dir(p.join("zdir")).unwrap();
    assert_eq!(
        names(p, SortKey::Name, false),
        ["zdir", ".hidden", "File1", "file2", "file10"]
    );
    assert_eq!(
        names(p, SortKey::Name, true),
        ["zdir", "file10", "file2", "File1", ".hidden"]
    );
}

#[test]
fn sorts_by_size() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("small"), "a").unwrap();
    fs::write(p.join("big"), "a".repeat(100)).unwrap();
    fs::write(p.join("mid"), "a".repeat(10)).unwrap();
    assert_eq!(names(p, SortKey::Size, false), ["big", "mid", "small"]);
}

#[test]
fn symlink_to_directory_counts_as_directory_and_broken_link_does_not_fail() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("real")).unwrap();
    symlink(p.join("real"), p.join("link")).unwrap();
    symlink(p.join("missing"), p.join("broken")).unwrap();
    let listing = navigation::read_dir(p, SortKey::Name, false).unwrap();
    let link = listing.entries.iter().find(|e| e.name == "link").unwrap();
    assert!(link.is_dir && link.is_symlink);
    let broken = listing.entries.iter().find(|e| e.name == "broken").unwrap();
    assert!(!broken.is_dir && broken.is_symlink);
}

#[test]
fn missing_directory_is_an_error_not_a_panic() {
    let dir = tempdir().unwrap();
    assert!(navigation::read_dir(&dir.path().join("nope"), SortKey::Name, false).is_err());
}

#[test]
fn unreadable_directory_reports_permission_denied() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let result = navigation::read_dir(&locked, SortKey::Name, false);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    // Running as root bypasses permission checks; only assert when they apply.
    if let Err(err) = result {
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    }
}

// ---- search -----------------------------------------------------------------------

#[test]
fn search_filters_case_insensitively_and_respects_hidden_files() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    for f in ["Report.md", "report_old.txt", "notes.txt", ".report_hidden"] {
        fs::write(p.join(f), "").unwrap();
    }
    let entries = navigation::read_dir(p, SortKey::Name, false)
        .unwrap()
        .entries;
    let pick = |q: &str, hidden: bool| -> Vec<String> {
        search::filter_indices(&entries, q, hidden)
            .into_iter()
            .map(|i| entries[i].name.clone())
            .collect()
    };
    assert_eq!(pick("REPORT", false), ["Report.md", "report_old.txt"]);
    assert_eq!(pick("report", true).len(), 3);
    assert_eq!(pick("", false).len(), 3);
    assert!(pick("zzz", true).is_empty());
}

// ---- create / rename ------------------------------------------------------------

#[test]
fn creates_files_and_directories_without_overwriting() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    let file = operations::create_file(p, "a b 'quoted' $name.txt").unwrap();
    assert!(file.is_file());
    fs::write(&file, "precious").unwrap();
    assert!(matches!(
        operations::create_file(p, "a b 'quoted' $name.txt"),
        Err(OpError::Exists(_))
    ));
    assert_eq!(fs::read_to_string(&file).unwrap(), "precious");

    assert!(operations::create_dir(p, "sub dir").unwrap().is_dir());
    assert!(matches!(
        operations::create_dir(p, "sub dir"),
        Err(OpError::Exists(_))
    ));
}

#[test]
fn rejects_invalid_names() {
    let dir = tempdir().unwrap();
    for bad in ["", "   ", ".", "..", "a/b", "nul\0byte", &"x".repeat(256)] {
        assert!(
            matches!(
                operations::create_file(dir.path(), bad),
                Err(OpError::InvalidName(_))
            ),
            "{bad:?} should be rejected"
        );
    }
}

#[test]
fn renames_and_detects_collisions() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    let a = p.join("a.txt");
    fs::write(&a, "A").unwrap();
    fs::write(p.join("b.txt"), "B").unwrap();

    assert!(matches!(
        operations::rename(&a, "b.txt"),
        Err(OpError::Exists(_))
    ));
    assert_eq!(fs::read_to_string(p.join("b.txt")).unwrap(), "B");
    assert!(
        operations::rename(&a, "a.txt").is_err(),
        "same name is refused"
    );
    assert!(operations::rename(&a, "x/y").is_err());

    let renamed = operations::rename(&a, "c d.txt").unwrap();
    assert_eq!(fs::read_to_string(renamed).unwrap(), "A");
    assert!(!a.exists());
}

#[test]
fn rename_refuses_to_replace_a_broken_symlink() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("a"), "").unwrap();
    symlink("nowhere", p.join("dangling")).unwrap();
    assert!(matches!(
        operations::rename(&p.join("a"), "dangling"),
        Err(OpError::Exists(_))
    ));
}

// ---- copy -----------------------------------------------------------------------

fn tree(dir: &Path) -> PathBuf {
    let src = dir.join("src");
    fs::create_dir_all(src.join("nested")).unwrap();
    fs::write(src.join("one.txt"), "1").unwrap();
    fs::write(src.join("nested/two.txt"), "2").unwrap();
    symlink("one.txt", src.join("link")).unwrap();
    src
}

#[test]
fn copies_directory_trees_including_symlinks_as_links() {
    let dir = tempdir().unwrap();
    let src = tree(dir.path());
    let dest = dir.path().join("dest");
    fs::create_dir(&dest).unwrap();

    let copied = operations::copy_path(&src, &dest).unwrap();
    assert_eq!(copied, dest.join("src"));
    assert_eq!(
        fs::read_to_string(copied.join("nested/two.txt")).unwrap(),
        "2"
    );
    assert!(fs::symlink_metadata(copied.join("link"))
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(src.join("one.txt").exists(), "source untouched");
}

#[test]
fn copy_never_overwrites_an_existing_destination() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("f.txt"), "new").unwrap();
    fs::create_dir(p.join("d")).unwrap();
    fs::write(p.join("d/f.txt"), "old").unwrap();
    assert!(matches!(
        operations::copy_path(&p.join("f.txt"), &p.join("d")),
        Err(OpError::Exists(_))
    ));
    assert_eq!(fs::read_to_string(p.join("d/f.txt")).unwrap(), "old");
}

#[test]
fn copy_into_same_directory_picks_a_unique_name() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("note.txt"), "x").unwrap();
    let first = operations::copy_path(&p.join("note.txt"), p).unwrap();
    let second = operations::copy_path(&p.join("note.txt"), p).unwrap();
    assert_eq!(first.file_name(), Some(OsStr::new("note copy.txt")));
    assert_eq!(second.file_name(), Some(OsStr::new("note copy 2.txt")));
}

#[test]
fn directory_cannot_be_copied_or_moved_into_itself() {
    let dir = tempdir().unwrap();
    let src = tree(dir.path());
    let inside = src.join("nested");
    assert!(matches!(
        operations::copy_path(&src, &inside),
        Err(OpError::Refused(_))
    ));
    assert!(matches!(
        operations::move_path(&src, &inside),
        Err(OpError::Refused(_))
    ));
    assert!(src.join("one.txt").exists());
    assert!(!inside.join("src").exists());
}

// ---- move -----------------------------------------------------------------------

#[test]
fn moves_files_and_refuses_collisions() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("d")).unwrap();
    fs::write(p.join("m.txt"), "payload").unwrap();
    let moved = operations::move_path(&p.join("m.txt"), &p.join("d")).unwrap();
    assert_eq!(fs::read_to_string(moved).unwrap(), "payload");
    assert!(!p.join("m.txt").exists());

    fs::write(p.join("m.txt"), "again").unwrap();
    assert!(matches!(
        operations::move_path(&p.join("m.txt"), &p.join("d")),
        Err(OpError::Exists(_))
    ));
    assert_eq!(fs::read_to_string(p.join("m.txt")).unwrap(), "again");
    assert_eq!(fs::read_to_string(p.join("d/m.txt")).unwrap(), "payload");
}

#[test]
fn moving_into_the_same_directory_is_refused() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("x"), "").unwrap();
    assert!(matches!(
        operations::move_path(&dir.path().join("x"), dir.path()),
        Err(OpError::Refused(_))
    ));
}

#[test]
fn batch_operations_report_each_failure_and_continue() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("d")).unwrap();
    fs::write(p.join("ok.txt"), "").unwrap();
    fs::write(p.join("clash.txt"), "new").unwrap();
    fs::write(p.join("d/clash.txt"), "old").unwrap();
    let report = operations::move_many(
        &[p.join("clash.txt"), p.join("ok.txt"), p.join("gone.txt")],
        &p.join("d"),
    );
    assert_eq!(report.done.len(), 1);
    assert_eq!(report.failed.len(), 2);
    assert!(p.join("d/ok.txt").exists());
    assert_eq!(fs::read_to_string(p.join("d/clash.txt")).unwrap(), "old");
}

// ---- delete ---------------------------------------------------------------------

#[test]
fn deleting_a_symlink_never_touches_its_target() {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("target")).unwrap();
    fs::write(p.join("target/keep.txt"), "keep").unwrap();
    symlink(p.join("target"), p.join("link")).unwrap();

    operations::remove_path(&p.join("link")).unwrap();
    assert!(fs::symlink_metadata(p.join("link")).is_err());
    assert_eq!(
        fs::read_to_string(p.join("target/keep.txt")).unwrap(),
        "keep"
    );
}

#[test]
fn deletes_directory_trees() {
    let dir = tempdir().unwrap();
    let src = tree(dir.path());
    let info = operations::describe_for_delete(&src, 1000);
    assert!(info.is_dir);
    assert_eq!(info.items, 4); // one.txt, link, nested, nested/two.txt
    operations::remove_path(&src).unwrap();
    assert!(!src.exists());
}

#[test]
fn describe_for_delete_respects_the_cap() {
    let dir = tempdir().unwrap();
    for i in 0..30 {
        fs::write(dir.path().join(format!("f{i}")), "").unwrap();
    }
    let info = operations::describe_for_delete(dir.path(), 10);
    assert!(info.capped);
    assert_eq!(info.items, 10);
}

#[test]
fn root_cannot_be_deleted() {
    assert!(matches!(
        operations::remove_path(Path::new("/")),
        Err(OpError::Refused(_))
    ));
    assert!(operations::check_deletable(Path::new("/")).is_err());
}

// ---- bulk rename ----------------------------------------------------------------

fn files(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|n| {
            let p = dir.join(n);
            fs::write(&p, n).unwrap();
            p
        })
        .collect()
}

#[test]
fn bulk_find_and_replace() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["IMG_1.jpg", "IMG_2.jpg", "notes.txt"]);
    let plan = bulk::plan(&paths, "IMG", "photo");
    let new: Vec<_> = plan.iter().map(|i| i.new_name.as_str()).collect();
    assert_eq!(new, ["photo_1.jpg", "photo_2.jpg", "notes.txt"]);
    assert_eq!(plan[2].status, ItemStatus::Unchanged);
    assert_eq!(bulk::change_count(&plan), 2);
    assert_eq!(bulk::error_count(&plan), 0);
}

#[test]
fn bulk_template_with_counter_and_extension() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["a.png", "b.png", "c.jpeg"]);
    let plan = bulk::plan(&paths, "", "holiday_{n:3}.{ext}");
    let new: Vec<_> = plan.iter().map(|i| i.new_name.as_str()).collect();
    assert_eq!(
        new,
        ["holiday_001.png", "holiday_002.png", "holiday_003.jpeg"]
    );
    assert_eq!(bulk::error_count(&plan), 0);
}

#[test]
fn bulk_detects_duplicate_targets() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["a.txt", "b.txt"]);
    let plan = bulk::plan(&paths, "", "same.txt");
    assert!(plan
        .iter()
        .all(|i| matches!(i.status, ItemStatus::Conflict(_))));
    assert_eq!(bulk::error_count(&plan), 2);
    let report = bulk::apply(&plan);
    assert!(
        report.done.is_empty(),
        "conflicting items are never applied"
    );
    assert!(dir.path().join("a.txt").exists() && dir.path().join("b.txt").exists());
}

#[test]
fn bulk_detects_collision_with_existing_file() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["a.txt", "taken.txt"]);
    let plan = bulk::plan(&paths[..1], "a", "taken");
    assert!(matches!(plan[0].status, ItemStatus::Conflict(_)));
    assert_eq!(
        fs::read_to_string(dir.path().join("taken.txt")).unwrap(),
        "taken.txt"
    );
}

#[test]
fn bulk_rejects_swaps_and_invalid_names() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["a1", "a2"]);
    // a1 -> a2 collides with the other selected file's current name.
    let plan = bulk::plan(&paths[..1], "a1", "a2");
    assert!(matches!(plan[0].status, ItemStatus::Conflict(_)));
    let plan = bulk::plan(&paths, "", "x/{n}");
    assert!(plan
        .iter()
        .all(|i| matches!(i.status, ItemStatus::Invalid(_))));
    let plan = bulk::plan(&paths, "a", "");
    assert!(plan.iter().all(|i| i.new_name == "1" || i.new_name == "2"));
}

#[test]
fn bulk_apply_renames_files() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["x one.txt", "x two.txt"]);
    let plan = bulk::plan(&paths, "x ", "y-");
    let report = bulk::apply(&plan);
    assert!(report.is_ok());
    assert_eq!(
        fs::read_to_string(dir.path().join("y-one.txt")).unwrap(),
        "x one.txt"
    );
    assert!(dir.path().join("y-two.txt").exists());
    assert!(!dir.path().join("x one.txt").exists());
}

#[test]
fn bulk_with_empty_inputs_changes_nothing() {
    let dir = tempdir().unwrap();
    let paths = files(dir.path(), &["a", "b"]);
    let plan = bulk::plan(&paths, "", "");
    assert_eq!(bulk::change_count(&plan), 0);
    assert_eq!(bulk::error_count(&plan), 0);
}

// ---- preview --------------------------------------------------------------------

#[test]
fn previews_text_with_line_limit() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("long.txt");
    fs::write(&f, "line\n".repeat(MAX_PREVIEW_LINES + 100)).unwrap();
    let pv = preview::build(&f);
    let Body::Text {
        lines, truncated, ..
    } = pv.body
    else {
        panic!("expected text")
    };
    assert_eq!(lines.len(), MAX_PREVIEW_LINES);
    assert!(truncated);
    assert!(pv.meta.is_some());
}

#[test]
fn large_files_are_only_partially_read() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("huge.log");
    // 8 MiB on a single line: nothing may be loaded beyond the limit.
    fs::write(&f, "x".repeat(8 * 1024 * 1024)).unwrap();
    let pv = preview::build(&f);
    let Body::Text {
        lines, truncated, ..
    } = pv.body
    else {
        panic!("expected text")
    };
    assert!(truncated);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].chars().count() <= 401);
}

#[test]
fn detects_binary_and_invalid_utf8() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join("a.bin");
    fs::write(&bin, [0x7f, b'E', b'L', b'F', 0, 1, 2, 3]).unwrap();
    assert!(matches!(preview::build(&bin).body, Body::Binary));
    let latin1 = dir.path().join("latin1.txt");
    fs::write(&latin1, [b'c', b'a', b'f', 0xe9, b'\n']).unwrap();
    assert!(matches!(preview::build(&latin1).body, Body::Binary));
}

#[test]
fn utf8_character_cut_by_the_limit_is_not_binary() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("wide.txt");
    // "é" is two bytes; make sure the limit lands in the middle of one.
    let mut text = "a".repeat(MAX_PREVIEW_BYTES - 1);
    text.push('é');
    text.push_str(&"b".repeat(100));
    fs::write(&f, text).unwrap();
    assert!(matches!(preview::build(&f).body, Body::Text { .. }));
}

#[test]
fn escape_sequences_in_files_are_neutralised() {
    let dir = tempdir().unwrap();
    let f = dir.path().join("evil.txt");
    fs::write(&f, "\x1b]0;pwned\x07 plain\x1b[2J").unwrap();
    let Body::Text { lines, .. } = preview::build(&f).body else {
        panic!("expected text")
    };
    assert!(lines
        .iter()
        .all(|l| !l.contains('\x1b') && !l.contains('\x07')));
}

#[test]
fn empty_file_and_directory_previews() {
    let dir = tempdir().unwrap();
    let empty = dir.path().join("empty");
    fs::write(&empty, "").unwrap();
    assert!(matches!(preview::build(&empty).body, Body::Message(_)));

    fs::create_dir(dir.path().join("d")).unwrap();
    fs::write(dir.path().join("d/f"), "").unwrap();
    fs::create_dir(dir.path().join("d/sub")).unwrap();
    let Body::Dir {
        names,
        total,
        capped,
    } = preview::build(&dir.path().join("d")).body
    else {
        panic!("expected dir")
    };
    assert_eq!(total, 2);
    assert!(!capped);
    assert_eq!(names[0], ("sub".to_string(), true), "directories first");
}

#[test]
fn missing_and_broken_paths_do_not_panic() {
    let dir = tempdir().unwrap();
    assert!(matches!(
        preview::build(&dir.path().join("nope")).body,
        Body::Message(_)
    ));
    symlink("nowhere", dir.path().join("broken")).unwrap();
    let pv = preview::build(&dir.path().join("broken"));
    assert!(matches!(pv.body, Body::Message(_)));
    assert_eq!(pv.meta.unwrap().kind, "Broken symlink");
}

#[test]
fn fifo_is_never_opened() {
    let dir = tempdir().unwrap();
    let fifo = dir.path().join("pipe");
    let made = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .is_ok_and(|s| s.success());
    if !made {
        eprintln!("mkfifo unavailable, skipping");
        return;
    }
    // Opening a fifo without a writer would block forever.
    assert!(matches!(preview::build(&fifo).body, Body::Message(_)));
}
