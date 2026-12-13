//! Configuration (`config.toml`) and persisted bookmarks (`bookmarks.toml`).

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::theme::Theme;

pub const DEFAULT_CONFIG: &str = r#"# Flux configuration

[general]
# One of: "Modern Minimal", "Nordic Dark", "Cyberpunk".
# A theme given on the command line (flux "Nordic Dark") overrides this.
default_theme = "Modern Minimal"
show_hidden = false
# Program used by the `o` key to open files (called as: opener <path>, no shell).
opener = "xdg-open"

[interface]
show_preview = true
show_git_status = true
# Nerd Font icons for files and folders (needs a Nerd Font in your terminal).
icons = true
# Mouse: drag the column borders, click to select, scroll wheel.
mouse = true
# Image previews: "auto", "kitty", "iterm2", "sixel", "halfblocks" or "none".
image_protocol = "auto"
"#;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub default_theme: String,
    pub show_hidden: bool,
    pub opener: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            default_theme: Theme::DEFAULT_NAME.to_string(),
            show_hidden: false,
            opener: "xdg-open".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Interface {
    pub show_preview: bool,
    pub show_git_status: bool,
    pub icons: bool,
    pub mouse: bool,
    pub image_protocol: String,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            show_preview: true,
            show_git_status: true,
            icons: true,
            mouse: true,
            image_protocol: "auto".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub interface: Interface,
}

/// A loaded configuration plus anything the user should be told about.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    pub warnings: Vec<String>,
}

/// `$FLUX_CONFIG_DIR`, else `$XDG_CONFIG_HOME/flux`, else `~/.config/flux`.
pub fn config_dir() -> Option<PathBuf> {
    let non_empty = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(dir) = non_empty("FLUX_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    if let Some(xdg) = non_empty("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("flux"));
    }
    non_empty("HOME").map(|home| PathBuf::from(home).join(".config").join("flux"))
}

pub fn config_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.toml"))
}

pub fn bookmarks_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("bookmarks.toml"))
}

impl Config {
    pub fn load() -> Loaded {
        match config_path() {
            Some(path) => Self::load_from(&path),
            None => Loaded {
                config: Config::default(),
                warnings: vec!["cannot locate a config directory; using defaults".into()],
            },
        }
    }

    /// Load `path`. A missing file is created with defaults; a malformed file
    /// is never touched; defaults are used and a warning is returned.
    pub fn load_from(path: &Path) -> Loaded {
        let mut warnings = Vec::new();
        let mut config = match fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(config) => config,
                Err(err) => {
                    let first = err.to_string();
                    let first = first.lines().next().unwrap_or("parse error");
                    warnings.push(format!(
                        "{}: {first}; using defaults (file left untouched)",
                        path.display()
                    ));
                    Config::default()
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                if let Err(err) = write_default(path) {
                    warnings.push(format!("could not create {}: {err}", path.display()));
                }
                Config::default()
            }
            Err(err) => {
                warnings.push(format!(
                    "cannot read {}: {err}; using defaults",
                    path.display()
                ));
                Config::default()
            }
        };
        config.validate(&mut warnings);
        Loaded { config, warnings }
    }

    fn validate(&mut self, warnings: &mut Vec<String>) {
        if Theme::by_name(&self.general.default_theme).is_err() {
            warnings.push(format!(
                "config: unknown default_theme '{}' (available: {}); using '{}'",
                self.general.default_theme,
                Theme::names().join(", "),
                Theme::DEFAULT_NAME
            ));
            self.general.default_theme = Theme::DEFAULT_NAME.to_string();
        }
        if crate::media::Protocol::parse(&self.interface.image_protocol).is_none() {
            warnings.push(format!(
                "config: unknown image_protocol '{}' (use auto, kitty, iterm2, sixel, halfblocks or none); using auto",
                self.interface.image_protocol
            ));
            self.interface.image_protocol = "auto".to_string();
        }
    }
}

/// Create the default config. `create_new` guarantees an existing file is
/// never overwritten, even if it appears between the read and the write.
fn write_default(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(DEFAULT_CONFIG.as_bytes())
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize)]
struct BookmarkFile {
    #[serde(default)]
    paths: Vec<PathBuf>,
}

#[derive(Debug, Default, Clone)]
pub struct Bookmarks {
    pub paths: Vec<PathBuf>,
    file: Option<PathBuf>,
}

impl Bookmarks {
    /// Bookmarks that are never written to disk (used in tests).
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Load from `file`. Returns a warning when the file exists but is unreadable.
    pub fn load(file: PathBuf) -> (Self, Option<String>) {
        let mut warning = None;
        let paths = match fs::read_to_string(&file) {
            Ok(text) => match toml::from_str::<BookmarkFile>(&text) {
                Ok(parsed) => parsed.paths,
                Err(err) => {
                    let msg = err.to_string();
                    warning = Some(format!(
                        "{}: {} (bookmarks not loaded; file left untouched)",
                        file.display(),
                        msg.lines().next().unwrap_or("parse error")
                    ));
                    Vec::new()
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(err) => {
                warning = Some(format!("cannot read {}: {err}", file.display()));
                Vec::new()
            }
        };
        (
            Self {
                paths,
                file: Some(file),
            },
            warning,
        )
    }

    /// Returns `Ok(false)` when the path was already bookmarked.
    pub fn add(&mut self, path: &Path) -> io::Result<bool> {
        if self.paths.iter().any(|p| p == path) {
            return Ok(false);
        }
        self.paths.push(path.to_path_buf());
        if let Err(err) = self.save() {
            self.paths.pop();
            return Err(err);
        }
        Ok(true)
    }

    pub fn remove(&mut self, index: usize) -> io::Result<Option<PathBuf>> {
        if index >= self.paths.len() {
            return Ok(None);
        }
        let removed = self.paths.remove(index);
        if let Err(err) = self.save() {
            self.paths.insert(index, removed);
            return Err(err);
        }
        Ok(Some(removed))
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let text = toml::to_string_pretty(&BookmarkFile {
            paths: self.paths.clone(),
        })
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, file)
    }
}
