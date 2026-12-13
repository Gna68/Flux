//! End-to-end behaviour driven through real key events, no terminal needed.

use std::{fs, path::Path};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use flux::{
    app::{App, Focus, Mode},
    config::{Bookmarks, Config},
    input::handle_key,
    theme::Theme,
};
use tempfile::{tempdir, TempDir};

fn app_in(dir: &Path) -> App {
    let mut config = Config::default();
    config.interface.show_git_status = false;
    App::new(
        config,
        Theme::default_theme(),
        dir.to_path_buf(),
        Bookmarks::in_memory(),
    )
    .unwrap()
}

fn press(app: &mut App, code: KeyCode) {
    handle_key(app, KeyEvent::new(code, KeyModifiers::NONE));
}

fn ch(app: &mut App, c: char) {
    let mods = if c.is_uppercase() {
        KeyModifiers::SHIFT
    } else {
        KeyModifiers::NONE
    };
    handle_key(app, KeyEvent::new(KeyCode::Char(c), mods));
}

fn ctrl(app: &mut App, c: char) {
    handle_key(app, KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        ch(app, c);
    }
}

fn visible(app: &App) -> Vec<String> {
    app.tab()
        .visible_entries()
        .map(|e| e.name.clone())
        .collect()
}

fn current(app: &App) -> String {
    app.tab().current().unwrap().name.clone()
}

fn sample() -> TempDir {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("alpha")).unwrap();
    fs::write(p.join("alpha/inside.txt"), "hello").unwrap();
    fs::create_dir(p.join("beta")).unwrap();
    fs::write(p.join("one.txt"), "1").unwrap();
    fs::write(p.join("two.txt"), "2").unwrap();
    fs::write(p.join(".secret"), "s").unwrap();
    dir
}

#[test]
fn navigates_into_and_out_of_directories() {
    let dir = sample();
    let mut app = app_in(dir.path());
    assert_eq!(visible(&app), ["alpha", "beta", "one.txt", "two.txt"]);

    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab().cwd, dir.path().join("alpha"));
    assert_eq!(visible(&app), ["inside.txt"]);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.tab().cwd, dir.path());
    assert_eq!(
        current(&app),
        "alpha",
        "cursor returns to the directory we left"
    );

    ch(&mut app, 'l'); // vim-style open
    assert_eq!(app.tab().cwd, dir.path().join("alpha"));
    ch(&mut app, 'h');
    assert_eq!(app.tab().cwd, dir.path());
}

#[test]
fn cursor_movement_home_end_and_bounds() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::Up);
    assert_eq!(current(&app), "alpha", "cannot move above the first item");
    ch(&mut app, 'j');
    press(&mut app, KeyCode::Down);
    assert_eq!(current(&app), "one.txt");
    press(&mut app, KeyCode::End);
    assert_eq!(current(&app), "two.txt");
    press(&mut app, KeyCode::Down);
    assert_eq!(current(&app), "two.txt", "cannot move below the last item");
    press(&mut app, KeyCode::Home);
    assert_eq!(current(&app), "alpha");
    ch(&mut app, 'G');
    assert_eq!(current(&app), "two.txt");
}

#[test]
fn hidden_files_can_be_toggled() {
    let dir = sample();
    let mut app = app_in(dir.path());
    assert!(!visible(&app).contains(&".secret".to_string()));
    ch(&mut app, '.');
    assert!(visible(&app).contains(&".secret".to_string()));
    ch(&mut app, '.');
    assert!(!visible(&app).contains(&".secret".to_string()));
}

#[test]
fn entering_an_unreadable_path_keeps_the_user_where_they_are() {
    let dir = sample();
    let mut app = app_in(dir.path());
    fs::remove_dir(dir.path().join("beta")).unwrap();
    ch(&mut app, 'j'); // cursor on the now-deleted "beta"
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab().cwd, dir.path());
    assert!(app.status.is_some());
}

#[test]
fn search_filters_live_and_escape_restores() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, '/');
    assert!(matches!(app.mode, Mode::Search));
    type_text(&mut app, "TWO");
    assert_eq!(visible(&app), ["two.txt"]);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Backspace);
    type_text(&mut app, ".TXT");
    assert_eq!(visible(&app), ["one.txt", "two.txt"]);

    press(&mut app, KeyCode::Enter); // keep filter, back to navigating
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(visible(&app).len(), 2);
    press(&mut app, KeyCode::Esc); // clear
    assert_eq!(visible(&app).len(), 4);

    ch(&mut app, '/');
    type_text(&mut app, "nomatch");
    assert!(visible(&app).is_empty());
    press(&mut app, KeyCode::Esc);
    assert_eq!(visible(&app).len(), 4);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn space_selects_and_a_toggles_all() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, ' ');
    ch(&mut app, ' ');
    assert_eq!(app.tab().selected.len(), 2);
    assert_eq!(current(&app), "one.txt", "space advances the cursor");
    ch(&mut app, 'a');
    assert_eq!(app.tab().selected.len(), 4);
    ch(&mut app, 'a');
    assert!(app.tab().selected.is_empty());
    ch(&mut app, ' ');
    press(&mut app, KeyCode::Esc);
    assert!(app.tab().selected.is_empty());
}

#[test]
fn creates_files_and_directories_and_reports_collisions() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, 'n');
    type_text(&mut app, "new file.txt");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(dir.path().join("new file.txt").is_file());
    assert_eq!(
        current(&app),
        "new file.txt",
        "cursor jumps to the new file"
    );

    ch(&mut app, 'N');
    type_text(&mut app, "folder");
    press(&mut app, KeyCode::Enter);
    assert!(dir.path().join("folder").is_dir());

    // Name collision: dialog stays open with an error, nothing is overwritten.
    fs::write(dir.path().join("one.txt"), "keep me").unwrap();
    ch(&mut app, 'n');
    type_text(&mut app, "one.txt");
    press(&mut app, KeyCode::Enter);
    let Mode::Input(state) = &app.mode else {
        panic!("dialog should stay open")
    };
    assert!(state.error.as_deref().unwrap().contains("already exists"));
    assert_eq!(
        fs::read_to_string(dir.path().join("one.txt")).unwrap(),
        "keep me"
    );
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn renames_with_prefilled_name_and_editing() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::End); // two.txt
    ch(&mut app, 'r');
    {
        let Mode::Input(state) = &app.mode else {
            panic!()
        };
        assert_eq!(state.input.value, "two.txt", "prefilled with current name");
    }
    for _ in 0..4 {
        press(&mut app, KeyCode::Backspace); // drop ".txt"
    }
    type_text(&mut app, "-renamed.md");
    press(&mut app, KeyCode::Enter);
    assert!(dir.path().join("two-renamed.md").exists());
    assert!(!dir.path().join("two.txt").exists());
    assert_eq!(current(&app), "two-renamed.md");
}

#[test]
fn rename_cursor_editing_keys_work() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::End);
    ch(&mut app, 'r');
    press(&mut app, KeyCode::Home);
    type_text(&mut app, "x_");
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Delete); // removes the "w" of "two"
    press(&mut app, KeyCode::Enter);
    assert!(dir.path().join("x_to.txt").exists());
}

#[test]
fn delete_requires_confirmation() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down); // one.txt
    ch(&mut app, 'd');
    assert!(matches!(app.mode, Mode::Confirm(_)));
    press(&mut app, KeyCode::Enter); // Enter must NOT confirm
    assert!(matches!(app.mode, Mode::Confirm(_)));
    ch(&mut app, 'n');
    assert!(dir.path().join("one.txt").exists());

    ch(&mut app, 'd');
    ch(&mut app, 'y');
    assert!(!dir.path().join("one.txt").exists());
    assert!(matches!(app.mode, Mode::Normal));
    assert!(!visible(&app).contains(&"one.txt".to_string()));
}

#[test]
fn deletes_a_whole_selection_including_directories() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, ' '); // alpha (has content)
    ch(&mut app, ' '); // beta
    ch(&mut app, 'd');
    {
        let Mode::Confirm(state) = &app.mode else {
            panic!()
        };
        assert_eq!(state.paths.len(), 2);
        assert!(
            state.lines[0].contains("1 items inside"),
            "{:?}",
            state.lines
        );
    }
    ch(&mut app, 'y');
    assert!(!dir.path().join("alpha").exists());
    assert!(!dir.path().join("beta").exists());
    assert!(dir.path().join("two.txt").exists());
}

#[test]
fn copy_then_paste_into_another_directory() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down); // one.txt
    ch(&mut app, 'c');
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Enter); // into alpha
    ch(&mut app, 'p');
    assert!(dir.path().join("alpha/one.txt").exists());
    assert!(
        dir.path().join("one.txt").exists(),
        "copy keeps the original"
    );
    assert_eq!(current(&app), "one.txt", "cursor lands on the pasted item");
    assert!(visible(&app).contains(&"one.txt".to_string()));
}

#[test]
fn move_then_paste_relocates_and_clears_clipboard() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::End); // two.txt
    ch(&mut app, 'm');
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Enter);
    ch(&mut app, 'p');
    assert!(dir.path().join("alpha/two.txt").exists());
    assert!(!dir.path().join("two.txt").exists());
    assert!(app.clipboard.is_none());
}

#[test]
fn paste_collision_never_overwrites_and_shows_the_error() {
    let dir = sample();
    fs::write(dir.path().join("alpha/one.txt"), "OLD").unwrap();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down); // one.txt
    ch(&mut app, 'c');
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Enter);
    ch(&mut app, 'p');
    assert_eq!(
        fs::read_to_string(dir.path().join("alpha/one.txt")).unwrap(),
        "OLD"
    );
    let Mode::Message(msg) = &app.mode else {
        panic!("expected an error message")
    };
    assert!(msg.is_error);
    assert!(msg.lines[0].contains("already exists"), "{:?}", msg.lines);
    press(&mut app, KeyCode::Char('x'));
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn copy_in_the_same_directory_creates_a_numbered_copy() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::End);
    ch(&mut app, 'c');
    ch(&mut app, 'p');
    assert!(dir.path().join("two copy.txt").exists());
    ch(&mut app, 'p');
    assert!(dir.path().join("two copy 2.txt").exists());
}

#[test]
fn bulk_rename_flow_with_preview_and_validation() {
    let dir = tempdir().unwrap();
    for f in ["a_old.txt", "b_old.txt", "c.txt"] {
        fs::write(dir.path().join(f), f).unwrap();
    }
    let mut app = app_in(dir.path());

    ch(&mut app, 'R');
    assert!(matches!(app.mode, Mode::Normal), "needs a selection first");

    ch(&mut app, ' ');
    ch(&mut app, ' ');
    ch(&mut app, 'R');
    assert!(matches!(app.mode, Mode::Bulk(_)));
    type_text(&mut app, "_old");
    press(&mut app, KeyCode::Tab);
    type_text(&mut app, "_new");
    {
        let Mode::Bulk(state) = &app.mode else {
            panic!()
        };
        let new: Vec<_> = state.items.iter().map(|i| i.new_name.as_str()).collect();
        assert_eq!(new, ["a_new.txt", "b_new.txt"], "preview before applying");
        assert!(dir.path().join("a_old.txt").exists(), "nothing applied yet");
    }
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Normal));
    assert!(dir.path().join("a_new.txt").exists());
    assert!(dir.path().join("b_new.txt").exists());
    assert!(dir.path().join("c.txt").exists());
    assert!(app.tab().selected.is_empty());
}

#[test]
fn bulk_rename_refuses_to_apply_with_collisions() {
    let dir = tempdir().unwrap();
    for f in ["a.txt", "b.txt"] {
        fs::write(dir.path().join(f), f).unwrap();
    }
    let mut app = app_in(dir.path());
    ch(&mut app, 'a');
    ch(&mut app, 'R');
    press(&mut app, KeyCode::Tab);
    type_text(&mut app, "same.txt");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Bulk(_)), "dialog stays open");
    assert!(dir.path().join("a.txt").exists() && dir.path().join("b.txt").exists());
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn tabs_keep_independent_state() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ctrl(&mut app, 't');
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active, 1);
    press(&mut app, KeyCode::Enter); // second tab enters alpha
    assert_eq!(app.tab().cwd, dir.path().join("alpha"));

    ch(&mut app, '[');
    assert_eq!(app.active, 0);
    assert_eq!(app.tab().cwd, dir.path(), "first tab did not move");
    ch(&mut app, ']');
    assert_eq!(app.tab().cwd, dir.path().join("alpha"));

    ctrl(&mut app, 'w');
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tab().cwd, dir.path());
    ctrl(&mut app, 'w');
    assert_eq!(app.tabs.len(), 1, "last tab cannot be closed");
}

#[test]
fn other_tabs_refresh_after_changes() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ctrl(&mut app, 't');
    ch(&mut app, 'n');
    type_text(&mut app, "fresh.txt");
    press(&mut app, KeyCode::Enter);
    ch(&mut app, '[');
    assert!(visible(&app).contains(&"fresh.txt".to_string()));
}

#[test]
fn bookmarks_add_open_remove_and_persist() {
    let dir = sample();
    let bm_file = dir.path().join("cfg").join("bookmarks.toml");
    let mut config = Config::default();
    config.interface.show_git_status = false;
    let (bookmarks, _) = Bookmarks::load(bm_file.clone());
    let mut app = App::new(
        config,
        Theme::default_theme(),
        dir.path().join("alpha"),
        bookmarks,
    )
    .unwrap();

    ch(&mut app, 'B');
    assert_eq!(app.bookmarks.paths, vec![dir.path().join("alpha")]);
    ch(&mut app, 'B'); // duplicate
    assert_eq!(app.bookmarks.paths.len(), 1);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.tab().cwd, dir.path());
    ch(&mut app, 'b');
    assert!(matches!(app.mode, Mode::Bookmarks(_)));
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(app.tab().cwd, dir.path().join("alpha"));

    let (reloaded, _) = Bookmarks::load(bm_file);
    assert_eq!(
        reloaded.paths,
        vec![dir.path().join("alpha")],
        "persisted to disk"
    );

    ch(&mut app, 'b');
    ch(&mut app, 'd');
    assert!(app.bookmarks.paths.is_empty());
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.mode, Mode::Normal));
}

#[test]
fn jumping_to_a_vanished_bookmark_reports_instead_of_crashing() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, 'B');
    let here = dir.path().to_path_buf();
    app.bookmarks.paths.push(here.join("gone"));
    ch(&mut app, 'b');
    ch(&mut app, 'j');
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Bookmarks(_)), "dialog stays open");
    assert_eq!(app.tab().cwd, here);
    assert!(app.status.is_some());
}

#[test]
fn tab_key_focuses_the_preview_and_scrolls_it() {
    let dir = sample();
    let mut app = app_in(dir.path());
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Preview);
    ch(&mut app, 'j');
    assert_eq!(app.preview_scroll, 1);
    assert_eq!(
        current(&app),
        "one.txt",
        "cursor does not move while preview has focus"
    );
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn sort_and_theme_switching() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a"), "x").unwrap();
    fs::write(dir.path().join("b"), "x".repeat(50)).unwrap();
    let mut app = app_in(dir.path());
    assert_eq!(visible(&app), ["a", "b"]);
    ch(&mut app, 's'); // size, biggest first
    assert_eq!(visible(&app), ["b", "a"]);
    ch(&mut app, 'S');
    assert_eq!(visible(&app), ["a", "b"]);

    let before = app.theme.name;
    ch(&mut app, 'T');
    assert_ne!(app.theme.name, before);
}

#[test]
fn quit_keys() {
    let dir = sample();
    let mut app = app_in(dir.path());
    ch(&mut app, 'q');
    assert!(app.should_quit);
    let mut app = app_in(dir.path());
    ctrl(&mut app, 'c');
    assert!(app.should_quit);
    // q inside a text dialog is just a letter.
    let mut app = app_in(dir.path());
    ch(&mut app, 'n');
    ch(&mut app, 'q');
    assert!(!app.should_quit);
}

#[test]
fn empty_directory_is_handled_everywhere() {
    let dir = tempdir().unwrap();
    let mut app = app_in(dir.path());
    for key in ['j', 'k', 'l', 'd', 'r', 'c', 'p', ' ', 'a', 'R', 'G', 'g'] {
        ch(&mut app, key);
        assert!(matches!(app.mode, Mode::Normal), "{key} left a dialog open");
    }
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Tab);
    assert!(!app.should_quit);
}
