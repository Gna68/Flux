use ratatui::{style::Color::Rgb, widgets::BorderType};

use super::Theme;

/// Neutral charcoal with a warm sand accent. Plain single-line borders,
/// nothing decorative: the quietest of the three themes.
pub fn theme() -> Theme {
    Theme {
        name: "Modern Minimal",
        bg: Rgb(32, 32, 34),
        fg: Rgb(204, 204, 204),
        dim: Rgb(112, 112, 118),
        border: Rgb(62, 62, 68),
        accent: Rgb(214, 176, 108),
        selection_bg: Rgb(58, 58, 64),
        selection_bg_dim: Rgb(44, 44, 48),
        marked: Rgb(214, 176, 108),
        dir: Rgb(160, 176, 192),
        symlink: Rgb(176, 156, 196),
        exec: Rgb(146, 186, 150),
        match_bg: Rgb(86, 74, 44),
        match_fg: Rgb(240, 220, 160),
        bar_bg: Rgb(40, 40, 43),
        ok: Rgb(146, 186, 150),
        warn: Rgb(214, 176, 108),
        error: Rgb(204, 108, 108),
        git_modified: Rgb(214, 176, 108),
        git_added: Rgb(146, 186, 150),
        git_deleted: Rgb(204, 108, 108),
        git_untracked: Rgb(150, 154, 164),
        git_renamed: Rgb(176, 156, 196),
        border_type: BorderType::Plain,
        syn_keyword: Rgb(190, 150, 200),
        syn_string: Rgb(150, 190, 140),
        syn_comment: Rgb(104, 108, 116),
        syn_number: Rgb(214, 150, 110),
        syn_function: Rgb(120, 170, 214),
        syn_type: Rgb(214, 190, 120),
        syn_constant: Rgb(214, 130, 120),
        syn_key: Rgb(120, 170, 214),
        syn_variable: Rgb(210, 150, 160),
    }
}
