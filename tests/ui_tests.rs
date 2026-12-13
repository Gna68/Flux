//! Renders the real UI into an in-memory terminal and inspects the result.

use std::{fs, path::Path};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use flux::{
    app::App,
    config::{Bookmarks, Config},
    input::handle_key,
    theme::Theme,
    ui,
};
use ratatui::{backend::TestBackend, Terminal};
use tempfile::tempdir;

fn app_in(dir: &Path, theme: Theme) -> App {
    let mut config = Config::default();
    config.interface.show_git_status = false;
    App::new(config, theme, dir.to_path_buf(), Bookmarks::in_memory()).unwrap()
}

fn key(app: &mut App, c: char) {
    handle_key(app, KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
}

fn render(app: &mut App, w: u16, h: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    app.refresh_preview();
    terminal.draw(|f| ui::draw(f, app)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..h {
        for x in 0..w {
            out.push_str(buffer.get(x, y).symbol());
        }
        out.push('\n');
    }
    out
}

fn fixture() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let p = dir.path();
    fs::create_dir(p.join("src")).unwrap();
    fs::write(
        p.join("Cargo.toml"),
        "[package]\nname = \"flux\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(p.join("README.md"), "# Flux\n").unwrap();
    fs::write(p.join("blob.bin"), [0u8, 1, 2, 3]).unwrap();
    dir
}

#[test]
fn full_three_column_layout() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, 'j'); // Cargo.toml (src is a dir listed first, so go to the first file)
    key(&mut app, 'j');
    let screen = render(&mut app, 120, 30);
    for expected in [
        "FLUX",
        "PARENT",
        "FILES",
        "PREVIEW",
        "Cargo.toml",
        "src",
        "NORMAL",
    ] {
        assert!(
            screen.contains(expected),
            "missing {expected:?} in:\n{screen}"
        );
    }
    assert!(
        screen.contains("name = \"flux\""),
        "text preview shown:\n{screen}"
    );
    assert!(
        screen.contains("Modern Minimal"),
        "theme name shown in the header"
    );
    assert!(screen.contains("items"), "status bar item count");
    assert!(screen.contains("Quit"), "footer hints");
}

#[test]
fn binary_and_directory_previews_render() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, 'G'); // last item: blob.bin sorts first among files; End = README? check both
    let mut seen_binary = false;
    for _ in 0..4 {
        let screen = render(&mut app, 120, 30);
        seen_binary |= screen.contains("Binary file");
        key(&mut app, 'k');
    }
    assert!(seen_binary, "binary fallback should be displayed");
    key(&mut app, 'g');
    assert!(
        render(&mut app, 120, 30).contains("items"),
        "directory info shown"
    );
}

#[test]
fn layout_degrades_gracefully() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    let medium = render(&mut app, 80, 24);
    assert!(!medium.contains("PARENT") && medium.contains("PREVIEW"));
    let narrow = render(&mut app, 50, 20);
    assert!(!narrow.contains("PARENT") && !narrow.contains("PREVIEW") && narrow.contains("FILES"));
    let tiny = render(&mut app, 30, 5);
    assert!(tiny.contains("too small"), "{tiny}");
    // Absurd sizes must never panic.
    for (w, h) in [(1, 1), (2, 2), (40, 8), (41, 9), (200, 60), (60, 3)] {
        render(&mut app, w, h);
    }
}

#[test]
fn every_theme_renders() {
    let dir = fixture();
    for theme in Theme::all() {
        let name = theme.name;
        let mut app = app_in(dir.path(), theme);
        let screen = render(&mut app, 100, 24);
        assert!(screen.contains(name), "{name} should show in the header");
    }
}

#[test]
fn all_dialogs_render_at_normal_and_minimum_sizes() {
    let dir = fixture();
    for (w, h) in [(120, 30), (40, 8)] {
        let mut app = app_in(dir.path(), Theme::default_theme());

        key(&mut app, '?');
        render(&mut app, w, h);
        key(&mut app, 'q');

        key(&mut app, 'n');
        render(&mut app, w, h);
        handle_key(&mut app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        key(&mut app, 'd');
        render(&mut app, w, h);
        key(&mut app, 'n');

        key(&mut app, 'b');
        render(&mut app, w, h);
        handle_key(&mut app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        key(&mut app, 'a');
        key(&mut app, 'R');
        render(&mut app, w, h);
        handle_key(&mut app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

        key(&mut app, '/');
        key(&mut app, 'x');
        render(&mut app, w, h);
    }
}

#[test]
fn help_lists_the_real_bindings() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, '?');
    let screen = render(&mut app, 120, 50);
    for fragment in [
        "Bulk rename",
        "Ctrl+T",
        "Paste clipboard",
        "Toggle hidden",
        "Quit",
    ] {
        assert!(
            screen.contains(fragment),
            "help is missing {fragment:?}:\n{screen}"
        );
    }
}

#[test]
fn bulk_dialog_shows_preview_of_new_names() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, 'a');
    key(&mut app, 'R');
    handle_key(&mut app, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "x_{n}".chars() {
        key(&mut app, c);
    }
    let screen = render(&mut app, 120, 30);
    assert!(screen.contains("x_1") && screen.contains("→"), "{screen}");
    assert!(
        screen.contains("will be renamed") || screen.contains("problem"),
        "{screen}"
    );
}

#[test]
fn long_lists_scroll_with_the_cursor() {
    let dir = tempdir().unwrap();
    for i in 0..500 {
        fs::write(dir.path().join(format!("file{i:03}.txt")), "").unwrap();
    }
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, 'G');
    let screen = render(&mut app, 100, 20);
    assert!(
        screen.contains("file499.txt"),
        "last item must be visible:\n{screen}"
    );
    assert!(!screen.contains("file000.txt"));
    key(&mut app, 'g');
    assert!(render(&mut app, 100, 20).contains("file000.txt"));
}

#[test]
fn hostile_and_wide_file_names_do_not_break_rendering() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("evil\x1b[2Jname"), "").unwrap();
    fs::write(
        dir.path()
            .join("日本語のとても長いファイル名日本語のとても長いファイル名.txt"),
        "",
    )
    .unwrap();
    fs::write(dir.path().join("x".repeat(200)), "").unwrap();
    let mut app = app_in(dir.path(), Theme::default_theme());
    for (w, h) in [(120, 20), (60, 12), (40, 8)] {
        let screen = render(&mut app, w, h);
        assert!(
            !screen.contains('\x1b'),
            "escape characters must not reach the terminal"
        );
    }
}

#[test]
fn search_highlight_and_status_bar_reflect_the_filter() {
    let dir = fixture();
    let mut app = app_in(dir.path(), Theme::default_theme());
    key(&mut app, '/');
    for c in "read".chars() {
        key(&mut app, c);
    }
    let screen = render(&mut app, 120, 24);
    assert!(screen.contains("README.md"));
    assert!(
        !screen.contains("Cargo.toml  "),
        "non-matching files are filtered out"
    );
    assert!(screen.contains("/read") && screen.contains("SEARCH"));
}

/// Distinct foreground colours used by cells whose text is inside the preview of `file`.
fn preview_colors(theme: Theme, file: &str, content: &str) -> (usize, String) {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join(file), content).unwrap();
    let mut app = app_in(dir.path(), theme);
    let (w, h) = (120u16, 30u16);
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    app.refresh_preview();
    terminal.draw(|f| ui::draw(f, &mut app)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let mut colors = std::collections::HashSet::new();
    let mut screen = String::new();
    for y in 0..h {
        for x in 0..w {
            let cell = buffer.get(x, y);
            screen.push_str(cell.symbol());
            // Preview panel is the right-hand ~42% of the screen; skip border and gutter columns.
            if x > 72 && y > 8 && !cell.symbol().trim().is_empty() {
                colors.insert(format!("{:?}", cell.fg));
            }
        }
        screen.push('\n');
    }
    (colors.len(), screen)
}

#[test]
fn code_preview_is_syntax_coloured_not_plain_white() {
    let rust =
        "// entry point\nfn main() {\n    let name = \"flux\";\n    println!(\"{}\", 42);\n}\n";
    for theme in Theme::all() {
        let name = theme.name;
        let (colors, screen) = preview_colors(theme, "main.rs", rust);
        assert!(
            screen.contains("Syntax"),
            "{name}: syntax row missing\n{screen}"
        );
        assert!(
            colors >= 5,
            "{name}: only {colors} distinct colours in the code preview\n{screen}"
        );
    }
}

#[test]
fn plain_text_preview_stays_single_coloured() {
    let (plain, _) = preview_colors(
        Theme::default_theme(),
        "notes.txt",
        "just some words\nand more words\n",
    );
    let (code, _) = preview_colors(
        Theme::default_theme(),
        "a.py",
        "def f(x):\n    return \"s\" + 1  # c\n",
    );
    assert!(
        code > plain,
        "code ({code}) should use more colours than plain text ({plain})"
    );
}

#[test]
fn laravel_style_files_are_highlighted_too() {
    let php = "<?php\n\nnamespace App\\Models;\n\nclass User extends Model\n{\n    // relations\n    public function posts() { return $this->hasMany(Post::class); }\n}\n";
    let (colors, screen) = preview_colors(Theme::default_theme(), "User.php", php);
    assert!(colors >= 5, "php preview should be coloured\n{screen}");
    let (colors, _) = preview_colors(
        Theme::default_theme(),
        "home.blade.php",
        "<div class=\"card\">\n  <h1>{{ $title }}</h1>\n</div>\n",
    );
    assert!(colors >= 4, "blade preview should be coloured");
}
