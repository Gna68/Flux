//! Icons, resizable columns (keyboard and mouse) and opening files externally.

use std::{fs, os::unix::fs::PermissionsExt, path::Path, thread, time::Duration};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use flux::{
    app::{App, Drag, LayoutPrefs},
    config::{Bookmarks, Config},
    input::{handle_key, handle_mouse},
    theme::Theme,
    ui,
};
use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;

fn app_in(dir: &Path, tweak: impl FnOnce(&mut Config)) -> App {
    let mut config = Config::default();
    config.interface.show_git_status = false;
    config.interface.image_protocol = "none".into();
    tweak(&mut config);
    App::new(
        config,
        Theme::default_theme(),
        dir.to_path_buf(),
        Bookmarks::in_memory(),
    )
    .unwrap()
}

fn key(app: &mut App, c: char) {
    handle_key(app, KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
}

fn draw(app: &mut App, w: u16, h: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    app.refresh_preview();
    terminal.draw(|f| ui::draw(f, app)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
    handle_mouse(
        app,
        MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        },
    );
}

// ---- icons -------------------------------------------------------------------------

#[test]
fn icons_are_drawn_for_folders_and_known_file_types_and_can_be_toggled() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("src")).unwrap();
    for f in [
        "main.rs",
        "app.py",
        "notes.txt",
        "photo.png",
        "settings.yaml",
    ] {
        fs::write(dir.path().join(f), "x").unwrap();
    }
    let mut app = app_in(dir.path(), |_| {});
    let screen = draw(&mut app, 120, 30);
    for (what, glyph) in [
        ("folder", '\u{f07b}'),
        ("rust", '\u{e7a8}'),
        ("python", '\u{e73c}'),
        ("text", '\u{f15c}'),
        ("image", '\u{f1c5}'),
        ("config", '\u{e615}'),
    ] {
        assert!(screen.contains(glyph), "missing {what} icon\n{screen}");
    }
    assert!(
        !screen.contains("src/"),
        "with icons the trailing slash is dropped"
    );

    key(&mut app, 'i');
    let plain = draw(&mut app, 120, 30);
    assert!(!plain.contains('\u{f07b}') && !plain.contains('\u{e7a8}'));
    assert!(
        plain.contains("src/"),
        "without icons directories get a slash"
    );
    key(&mut app, 'i');
    assert!(draw(&mut app, 120, 30).contains('\u{f07b}'));
}

#[test]
fn icons_can_start_disabled_from_the_config() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("d")).unwrap();
    let mut app = app_in(dir.path(), |c| c.interface.icons = false);
    assert!(!draw(&mut app, 100, 20).contains('\u{f07b}'));
}

#[test]
fn long_names_with_icons_still_fit_the_column() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("x".repeat(120) + ".rs"), "").unwrap();
    let mut app = app_in(dir.path(), |_| {});
    for w in [40, 60, 100, 160] {
        draw(&mut app, w, 12); // must not panic or overflow
    }
}

// ---- keyboard column resizing ----------------------------------------------------------

#[test]
fn angle_brackets_move_the_files_preview_border() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    let before = app.layout;
    key(&mut app, '>');
    assert_eq!(app.layout.files_pct, before.files_pct + 2);
    assert_eq!(app.layout.preview_pct(), before.preview_pct() - 2);
    key(&mut app, '<');
    key(&mut app, '<');
    assert_eq!(app.layout.files_pct, before.files_pct - 2);
    assert_eq!(
        app.layout.parent_pct, before.parent_pct,
        "parent column untouched"
    );
}

#[test]
fn braces_move_the_parent_files_border_and_equals_resets() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    key(&mut app, '}');
    key(&mut app, '}');
    assert_eq!(app.layout.parent_pct, LayoutPrefs::default().parent_pct + 4);
    key(&mut app, '{');
    assert_eq!(app.layout.parent_pct, LayoutPrefs::default().parent_pct + 2);
    key(&mut app, '=');
    assert_eq!(app.layout, LayoutPrefs::default());
}

#[test]
fn columns_can_never_be_resized_out_of_existence() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    for _ in 0..100 {
        key(&mut app, '>');
    }
    assert!(app.layout.preview_pct() >= LayoutPrefs::MIN_COLUMN);
    for _ in 0..100 {
        key(&mut app, '<');
    }
    assert!(app.layout.files_pct >= LayoutPrefs::MIN_COLUMN);
    for _ in 0..100 {
        key(&mut app, '}');
    }
    assert!(app.layout.parent_pct <= LayoutPrefs::MAX_PARENT);
    assert!(
        app.layout.files_pct >= LayoutPrefs::MIN_COLUMN
            && app.layout.preview_pct() >= LayoutPrefs::MIN_COLUMN
    );
    for _ in 0..100 {
        key(&mut app, '{');
    }
    assert!(app.layout.parent_pct >= LayoutPrefs::MIN_PARENT);
    assert_eq!(
        app.layout.parent_pct + app.layout.files_pct + app.layout.preview_pct(),
        100
    );
}

#[test]
fn resizing_changes_the_rendered_panel_widths() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 160, 30);
    let before = app.areas.unwrap().columns;
    for _ in 0..5 {
        key(&mut app, '>');
    }
    draw(&mut app, 160, 30);
    let after = app.areas.unwrap().columns;
    assert!(after.files.width > before.files.width);
    assert!(after.preview.unwrap().width < before.preview.unwrap().width);
}

// ---- mouse -------------------------------------------------------------------------------

#[test]
fn dragging_the_files_preview_border_resizes_the_columns() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 200, 30);
    let cols = app.areas.unwrap().columns;
    let preview_x = cols.preview.unwrap().x;

    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        preview_x,
        10,
    );
    assert_eq!(app.drag, Some(Drag::PreviewBorder));
    // Drag the border to 70% of the width (140 of 200 columns).
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), 140, 10);
    mouse(&mut app, MouseEventKind::Up(MouseButton::Left), 140, 10);
    assert_eq!(app.drag, None);
    assert_eq!(app.layout.parent_pct + app.layout.files_pct, 70);

    draw(&mut app, 200, 30);
    let moved = app.areas.unwrap().columns.preview.unwrap().x;
    assert!(
        (i32::from(moved) - 140).abs() <= 2,
        "border now near column 140, got {moved}"
    );
}

#[test]
fn dragging_the_parent_files_border_works_and_respects_limits() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 200, 30);
    let files_x = app.areas.unwrap().columns.files.x;
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        files_x,
        5,
    );
    assert_eq!(app.drag, Some(Drag::ParentBorder));
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), 60, 5);
    assert_eq!(app.layout.parent_pct, 30);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), 199, 5);
    assert!(app.layout.parent_pct <= LayoutPrefs::MAX_PARENT);
    assert!(app.layout.preview_pct() >= LayoutPrefs::MIN_COLUMN);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), 0, 5);
    assert_eq!(app.layout.parent_pct, LayoutPrefs::MIN_PARENT);
    mouse(&mut app, MouseEventKind::Up(MouseButton::Left), 0, 5);
}

#[test]
fn a_drag_that_did_not_start_on_a_border_does_nothing() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a"), "").unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 200, 30);
    let before = app.layout;
    mouse(&mut app, MouseEventKind::Down(MouseButton::Left), 100, 5);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), 150, 5);
    assert_eq!(app.layout, before);
    assert_eq!(app.drag, None);
}

#[test]
fn clicking_a_file_moves_the_cursor_and_the_wheel_scrolls() {
    let dir = tempdir().unwrap();
    for i in 0..30 {
        fs::write(dir.path().join(format!("f{i:02}.txt")), "").unwrap();
    }
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 160, 40);
    let files = app.areas.unwrap().columns.files;
    // Row 0 of the list is one line below the top border.
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        files.x + 5,
        files.y + 1 + 4,
    );
    assert_eq!(app.tab().current().unwrap().name, "f04.txt");
    mouse(
        &mut app,
        MouseEventKind::ScrollDown,
        files.x + 5,
        files.y + 3,
    );
    assert_eq!(app.tab().current().unwrap().name, "f07.txt");
    mouse(&mut app, MouseEventKind::ScrollUp, files.x + 5, files.y + 3);
    assert_eq!(app.tab().current().unwrap().name, "f04.txt");
}

#[test]
fn clicking_the_preview_focuses_it_and_the_wheel_scrolls_it() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("long.txt"), "line\n".repeat(200)).unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 160, 30);
    let preview = app.areas.unwrap().columns.preview.unwrap();
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        preview.x + 10,
        preview.y + 10,
    );
    assert_eq!(app.focus, flux::app::Focus::Preview);
    mouse(
        &mut app,
        MouseEventKind::ScrollDown,
        preview.x + 10,
        preview.y + 10,
    );
    assert_eq!(app.preview_scroll, 3);
    assert_eq!(app.tab().cursor, 0, "the file list did not move");
}

#[test]
fn mouse_is_ignored_while_a_dialog_is_open() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a"), "").unwrap();
    fs::write(dir.path().join("b"), "").unwrap();
    let mut app = app_in(dir.path(), |_| {});
    draw(&mut app, 160, 30);
    let files = app.areas.unwrap().columns.files;
    key(&mut app, '?');
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        files.x + 3,
        files.y + 2,
    );
    assert_eq!(app.tab().cursor, 0);
}

// ---- open with the default application -----------------------------------------------------

#[test]
fn o_runs_the_opener_with_the_path_as_one_argument_and_no_shell() {
    let dir = tempdir().unwrap();
    let out = dir.path().join("captured.txt");
    let script = dir.path().join("fake-open.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$#\" \"$1\" > '{}'\n",
            out.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

    let work = dir.path().join("work");
    fs::create_dir(&work).unwrap();
    let nasty = "evil name; touch pwned $(touch pwned2) `x`.txt";
    fs::write(work.join(nasty), "").unwrap();

    let program = script.to_string_lossy().to_string();
    let mut app = app_in(&work, |c| c.general.opener = program);
    key(&mut app, 'o');
    assert!(app.status.as_ref().unwrap().text.contains("Opening"));

    for _ in 0..300 {
        if out.exists() && fs::read_to_string(&out).is_ok_and(|t| t.lines().count() == 2) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let captured = fs::read_to_string(&out).expect("opener was run");
    let mut lines = captured.lines();
    assert_eq!(lines.next(), Some("1"), "exactly one argument");
    assert_eq!(
        lines.next().map(Path::new),
        Some(work.join(nasty).as_path())
    );
    assert!(
        !work.join("pwned").exists()
            && !work.join("pwned2").exists()
            && !dir.path().join("pwned").exists()
    );
}

#[test]
fn a_missing_opener_reports_an_error_instead_of_crashing() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "").unwrap();
    let mut app = app_in(dir.path(), |c| {
        c.general.opener = "definitely-not-installed-xyz".into()
    });
    key(&mut app, 'o');
    let status = app.status.as_ref().unwrap();
    assert_eq!(status.level, flux::theme::Level::Error);
    assert!(status.text.contains("definitely-not-installed-xyz"));
}

#[test]
fn o_in_an_empty_directory_does_nothing() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path(), |_| {});
    key(&mut app, 'o');
    assert!(app.status.is_none());
}
