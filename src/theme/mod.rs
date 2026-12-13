//! Centralised theme system. Application logic never hard-codes colours;
//! adding a theme means adding one file here and one entry in [`Theme::all`].

use ratatui::{
    style::{Color, Modifier, Style},
    widgets::BorderType,
};
use thiserror::Error;

mod cyberpunk;
mod modern_minimal;
mod nordic_dark;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ThemeError {
    #[error("unknown theme '{requested}'. Available themes: {available}")]
    Unknown {
        requested: String,
        available: String,
    },
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub fg: Color,
    pub dim: Color,
    pub border: Color,
    pub accent: Color,
    /// Background of the cursor row (focused panel).
    pub selection_bg: Color,
    /// Background of the cursor row (unfocused panel).
    pub selection_bg_dim: Color,
    /// Marker colour for multi-selected items.
    pub marked: Color,
    pub dir: Color,
    pub symlink: Color,
    pub exec: Color,
    pub match_bg: Color,
    pub match_fg: Color,
    pub bar_bg: Color,
    pub ok: Color,
    pub warn: Color,
    pub error: Color,
    pub git_modified: Color,
    pub git_added: Color,
    pub git_deleted: Color,
    pub git_untracked: Color,
    pub git_renamed: Color,
    /// Panel and dialog border style; part of each theme's character.
    pub border_type: BorderType,
    pub syn_keyword: Color,
    pub syn_string: Color,
    pub syn_comment: Color,
    pub syn_number: Color,
    pub syn_function: Color,
    pub syn_type: Color,
    pub syn_constant: Color,
    pub syn_key: Color,
    pub syn_variable: Color,
}

impl Theme {
    pub const DEFAULT_NAME: &'static str = "Modern Minimal";

    pub fn all() -> Vec<Theme> {
        vec![
            modern_minimal::theme(),
            nordic_dark::theme(),
            cyberpunk::theme(),
        ]
    }

    pub fn names() -> Vec<&'static str> {
        Self::all().iter().map(|t| t.name).collect()
    }

    /// Case-insensitive lookup. `-` and `_` are treated as spaces, so
    /// `nordic-dark` works too.
    pub fn by_name(name: &str) -> Result<Theme, ThemeError> {
        let wanted = normalize(name);
        Self::all()
            .into_iter()
            .find(|t| normalize(t.name) == wanted)
            .ok_or_else(|| ThemeError::Unknown {
                requested: name.trim().to_string(),
                available: Self::names().join(", "),
            })
    }

    pub fn default_theme() -> Theme {
        modern_minimal::theme()
    }

    /// The theme after this one (wraps around). Used by the runtime theme switch.
    pub fn next(&self) -> Theme {
        let all = Self::all();
        let idx = all.iter().position(|t| t.name == self.name).unwrap_or(0);
        all[(idx + 1) % all.len()].clone()
    }

    // ---- style helpers -------------------------------------------------

    pub fn base(&self) -> Style {
        Style::new().fg(self.fg).bg(self.bg)
    }

    pub fn dim_style(&self) -> Style {
        Style::new().fg(self.dim).bg(self.bg)
    }

    pub fn accent_style(&self) -> Style {
        Style::new().fg(self.accent).bg(self.bg)
    }

    pub fn border_style(&self, active: bool) -> Style {
        let fg = if active { self.accent } else { self.border };
        Style::new().fg(fg).bg(self.bg)
    }

    pub fn title_style(&self, active: bool) -> Style {
        if active {
            Style::new()
                .fg(self.accent)
                .bg(self.bg)
                .add_modifier(Modifier::BOLD)
        } else {
            self.dim_style()
        }
    }

    /// Cursor row. Only the background is set so item colours stay visible.
    pub fn cursor_style(&self, focused: bool) -> Style {
        let bg = if focused {
            self.selection_bg
        } else {
            self.selection_bg_dim
        };
        let style = Style::new().bg(bg);
        if focused {
            style.add_modifier(Modifier::BOLD)
        } else {
            style
        }
    }

    pub fn bar_style(&self) -> Style {
        Style::new().fg(self.dim).bg(self.bar_bg)
    }

    pub fn level_color(&self, level: Level) -> Color {
        match level {
            Level::Info => self.fg,
            Level::Ok => self.ok,
            Level::Warn => self.warn,
            Level::Error => self.error,
        }
    }
}

/// Severity of a status message; lives here so themes can colour it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace(['-', '_'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
