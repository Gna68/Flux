//! Nerd Font icons for files and folders (the style used by superfile).
//! Only code points from the long-stable Font Awesome, Devicons, Seti and
//! Octicons ranges are used, so they render in any Nerd Font v2 or v3.

/// A glyph plus an optional fixed colour (`None` = use the theme colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon {
    pub glyph: char,
    pub rgb: Option<(u8, u8, u8)>,
}

const fn icon(glyph: char, r: u8, g: u8, b: u8) -> Icon {
    Icon {
        glyph,
        rgb: Some((r, g, b)),
    }
}

const fn plain(glyph: char) -> Icon {
    Icon { glyph, rgb: None }
}

const FOLDER: Icon = plain('\u{f07b}');
const FILE: Icon = plain('\u{f15b}');
const TEXT: Icon = plain('\u{f15c}');
const CONFIG: Icon = icon('\u{e615}', 150, 156, 170);
const IMAGE: Icon = icon('\u{f1c5}', 176, 132, 208);
const AUDIO: Icon = icon('\u{f1c7}', 110, 200, 200);
const VIDEO: Icon = icon('\u{f1c8}', 230, 128, 164);
const ARCHIVE: Icon = icon('\u{f1c6}', 214, 172, 96);
const PDF: Icon = icon('\u{f1c1}', 224, 84, 84);
const CODE: Icon = icon('\u{f1c9}', 150, 190, 150);
const SHELL: Icon = icon('\u{f120}', 126, 200, 126);
const GIT: Icon = icon('\u{e702}', 240, 96, 64);
const LOCK: Icon = icon('\u{f023}', 160, 160, 168);
const KEY: Icon = icon('\u{f084}', 214, 190, 100);

pub fn icon_for(name: &str, is_dir: bool, is_symlink: bool, executable: bool) -> Icon {
    let lower = name.to_lowercase();
    if is_symlink {
        return icon('\u{f0c1}', 170, 140, 210);
    }
    if is_dir {
        return match lower.as_str() {
            ".git" | ".github" | ".gitlab" => GIT,
            "node_modules" => icon('\u{e718}', 204, 66, 60),
            ".config" | "config" => plain('\u{f013}'),
            _ => FOLDER,
        };
    }
    if let Some(found) = by_name(&lower) {
        return found;
    }
    let ext = lower.rsplit_once('.').map(|(_, e)| e);
    if let Some(found) = ext.and_then(by_extension) {
        return found;
    }
    if executable {
        return SHELL;
    }
    FILE
}

fn by_name(name: &str) -> Option<Icon> {
    Some(match name {
        "cargo.toml" | "cargo.lock" => icon('\u{e7a8}', 222, 143, 96),
        "package.json" | "package-lock.json" => icon('\u{e718}', 204, 66, 60),
        "composer.json" | "composer.lock" | "artisan" => icon('\u{e73d}', 137, 147, 203),
        "dockerfile" | "containerfile" | "docker-compose.yml" | "docker-compose.yaml" => {
            icon('\u{e7b0}', 36, 150, 237)
        }
        "makefile" | "pkgbuild" | "justfile" => SHELL,
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitconfig" => GIT,
        ".env" | ".envrc" => KEY,
        ".bashrc" | ".zshrc" | ".profile" | ".bash_profile" => SHELL,
        "readme" | "readme.md" | "readme.txt" | "license" | "license.md" | "copying" => {
            icon('\u{f15c}', 140, 180, 220)
        }
        _ if name.starts_with(".env.") => KEY,
        _ if name.ends_with(".blade.php") => icon('\u{e73d}', 240, 100, 80),
        _ => return None,
    })
}

fn by_extension(ext: &str) -> Option<Icon> {
    Some(match ext {
        "rs" => icon('\u{e7a8}', 222, 143, 96),
        "py" | "pyw" | "pyc" => icon('\u{e73c}', 90, 150, 206),
        "js" | "mjs" | "cjs" => icon('\u{e74e}', 240, 219, 79),
        "ts" => icon('\u{e628}', 49, 130, 206),
        "jsx" | "tsx" => icon('\u{e7ba}', 97, 218, 251),
        "json" | "jsonc" | "json5" => icon('\u{e60b}', 214, 200, 90),
        "toml" | "ini" | "cfg" | "conf" | "yaml" | "yml" | "desktop" | "service" => CONFIG,
        "md" | "markdown" => icon('\u{e73e}', 130, 170, 214),
        "html" | "htm" | "xhtml" | "xml" | "svg" | "vue" => icon('\u{e736}', 228, 90, 50),
        "css" | "scss" | "less" | "sass" => icon('\u{e749}', 66, 165, 245),
        "php" => icon('\u{e73d}', 137, 147, 203),
        "go" => icon('\u{e724}', 0, 173, 216),
        "java" | "jar" | "kt" | "kts" | "scala" => icon('\u{e738}', 230, 110, 70),
        "c" | "h" => icon('\u{e61e}', 90, 140, 204),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => icon('\u{e61d}', 100, 150, 214),
        "cs" => CODE,
        "lua" => icon('\u{e620}', 80, 130, 224),
        "sql" | "db" | "sqlite" | "sqlite3" => icon('\u{e706}', 220, 200, 120),
        "sh" | "bash" | "zsh" | "fish" => SHELL,
        "lock" => LOCK,
        "pem" | "key" | "crt" | "gpg" | "asc" => KEY,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tiff" | "avif" | "heic" => IMAGE,
        "mp3" | "flac" | "wav" | "ogg" | "m4a" | "opus" | "aac" => AUDIO,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "flv" => VIDEO,
        "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" | "tgz" => ARCHIVE,
        "pdf" | "epub" => PDF,
        "doc" | "docx" | "odt" => icon('\u{f1c2}', 70, 130, 210),
        "xls" | "xlsx" | "ods" | "csv" => icon('\u{f1c3}', 80, 170, 100),
        "ppt" | "pptx" | "odp" => icon('\u{f1c4}', 220, 120, 70),
        "txt" | "log" | "text" | "rtf" => TEXT,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_special_folders() {
        assert_eq!(icon_for("src", true, false, false).glyph, '\u{f07b}');
        assert_eq!(icon_for(".git", true, false, false).glyph, '\u{e702}');
        assert_eq!(
            icon_for("node_modules", true, false, false).glyph,
            '\u{e718}'
        );
    }

    #[test]
    fn languages_by_extension_case_insensitive() {
        assert_eq!(icon_for("main.rs", false, false, false).glyph, '\u{e7a8}');
        assert_eq!(icon_for("MAIN.RS", false, false, false).glyph, '\u{e7a8}');
        assert_eq!(icon_for("app.py", false, false, false).glyph, '\u{e73c}');
        assert_eq!(icon_for("User.php", false, false, false).glyph, '\u{e73d}');
        assert_eq!(icon_for("photo.JPG", false, false, false).glyph, '\u{f1c5}');
    }

    #[test]
    fn special_names_win_over_extensions() {
        assert_eq!(
            icon_for("Cargo.toml", false, false, false).glyph,
            '\u{e7a8}'
        );
        assert_eq!(
            icon_for("Dockerfile", false, false, false).glyph,
            '\u{e7b0}'
        );
        assert_eq!(
            icon_for(".gitignore", false, false, false).glyph,
            '\u{e702}'
        );
        assert_eq!(
            icon_for("home.blade.php", false, false, false).glyph,
            '\u{e73d}'
        );
    }

    #[test]
    fn fallbacks() {
        assert_eq!(icon_for("mystery", false, false, false).glyph, '\u{f15b}');
        assert_eq!(icon_for("mystery", false, false, true).glyph, '\u{f120}');
        assert_eq!(icon_for("link", false, true, false).glyph, '\u{f0c1}');
        assert_eq!(icon_for("noext.", false, false, false).glyph, '\u{f15b}');
    }

    #[test]
    fn every_icon_is_a_private_use_glyph() {
        for name in [
            "a.rs", "a.py", "a.js", "a.ts", "a.json", "a.md", "a.html", "a.css", "a.go", "a.c",
            "a.zip", "a.pdf", "a.mp3", "a.mp4", "a.png",
        ] {
            let g = icon_for(name, false, false, false).glyph as u32;
            assert!((0xe000..=0xf8ff).contains(&g), "{name}: U+{g:x}");
        }
    }
}
