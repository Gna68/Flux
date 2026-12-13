use std::fs;

use flux::config::{Bookmarks, Config, DEFAULT_CONFIG};
use tempfile::tempdir;

#[test]
fn default_text_matches_default_struct() {
    let parsed: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
    assert_eq!(parsed, Config::default());
}

#[test]
fn missing_file_is_created_with_defaults() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nested").join("config.toml");
    let loaded = Config::load_from(&path);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.config, Config::default());
    assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
}

#[test]
fn existing_config_is_read_and_never_rewritten() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let text = "[general]\ndefault_theme = \"Cyberpunk\"\nshow_hidden = true\n";
    fs::write(&path, text).unwrap();
    let loaded = Config::load_from(&path);
    assert!(loaded.warnings.is_empty());
    assert_eq!(loaded.config.general.default_theme, "Cyberpunk");
    assert!(loaded.config.general.show_hidden);
    // Missing sections fall back to defaults.
    assert!(loaded.config.interface.show_preview);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn malformed_config_falls_back_and_stays_untouched() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let text = "[general\ndefault_theme = ";
    fs::write(&path, text).unwrap();
    let loaded = Config::load_from(&path);
    assert_eq!(loaded.config, Config::default());
    assert_eq!(loaded.warnings.len(), 1);
    assert!(loaded.warnings[0].contains("untouched"));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn wrong_value_types_are_reported() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "[interface]\nshow_preview = \"yes\"\n").unwrap();
    let loaded = Config::load_from(&path);
    assert_eq!(loaded.config, Config::default());
    assert_eq!(loaded.warnings.len(), 1);
}

#[test]
fn unknown_default_theme_is_replaced_with_a_warning() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(&path, "[general]\ndefault_theme = \"Nope\"\n").unwrap();
    let loaded = Config::load_from(&path);
    assert_eq!(loaded.config.general.default_theme, "Modern Minimal");
    assert_eq!(loaded.warnings.len(), 1);
    assert!(loaded.warnings[0].contains("Nope"));
    assert!(loaded.warnings[0].contains("Cyberpunk"));
}

#[test]
fn bookmarks_persist_between_sessions() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("bookmarks.toml");
    let (mut bookmarks, warning) = Bookmarks::load(file.clone());
    assert!(warning.is_none());
    assert!(bookmarks.add(std::path::Path::new("/tmp")).unwrap());
    assert!(bookmarks.add(std::path::Path::new("/usr")).unwrap());
    assert!(
        !bookmarks.add(std::path::Path::new("/tmp")).unwrap(),
        "no duplicates"
    );

    let (reloaded, warning) = Bookmarks::load(file.clone());
    assert!(warning.is_none());
    assert_eq!(reloaded.paths.len(), 2);

    let (mut reloaded, _) = Bookmarks::load(file.clone());
    let removed = reloaded.remove(0).unwrap();
    assert_eq!(removed.as_deref(), Some(std::path::Path::new("/tmp")));
    let (again, _) = Bookmarks::load(file);
    assert_eq!(again.paths, vec![std::path::PathBuf::from("/usr")]);
}

#[test]
fn corrupt_bookmark_file_is_reported_not_overwritten() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("bookmarks.toml");
    fs::write(&file, "paths = [").unwrap();
    let (bookmarks, warning) = Bookmarks::load(file.clone());
    assert!(bookmarks.paths.is_empty());
    assert!(warning.is_some());
    assert_eq!(fs::read_to_string(&file).unwrap(), "paths = [");
}

#[test]
fn new_interface_options_have_sensible_defaults() {
    let config = Config::default();
    assert!(config.interface.icons && config.interface.mouse);
    assert_eq!(config.interface.image_protocol, "auto");
    assert_eq!(config.general.opener, "xdg-open");
}

#[test]
fn unknown_image_protocol_is_reported_and_replaced() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    fs::write(
        &path,
        "[interface]\nimage_protocol = \"hologram\"\nicons = false\n",
    )
    .unwrap();
    let loaded = Config::load_from(&path);
    assert_eq!(loaded.config.interface.image_protocol, "auto");
    assert!(!loaded.config.interface.icons, "other settings are kept");
    assert_eq!(loaded.warnings.len(), 1);
    assert!(loaded.warnings[0].contains("hologram"));
}

#[test]
fn every_documented_image_protocol_is_accepted() {
    let dir = tempdir().unwrap();
    for value in ["auto", "kitty", "iterm2", "sixel", "halfblocks", "none"] {
        let path = dir.path().join(format!("{value}.toml"));
        fs::write(
            &path,
            format!("[interface]\nimage_protocol = \"{value}\"\n"),
        )
        .unwrap();
        assert!(Config::load_from(&path).warnings.is_empty(), "{value}");
    }
}
