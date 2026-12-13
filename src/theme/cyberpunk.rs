use ratatui::{style::Color::Rgb, widgets::BorderType};

use super::Theme;

/// Near-black violet with magenta as the active colour and cyan for
/// directories. Double-line borders make it unmistakable at a glance.
pub fn theme() -> Theme {
    Theme {
        name: "Cyberpunk",
        bg: Rgb(14, 11, 26),
        fg: Rgb(224, 222, 240),
        dim: Rgb(116, 110, 152),
        border: Rgb(64, 48, 110),
        accent: Rgb(255, 64, 160),
        selection_bg: Rgb(66, 22, 98),
        selection_bg_dim: Rgb(36, 22, 60),
        marked: Rgb(255, 224, 64),
        dir: Rgb(0, 214, 240),
        symlink: Rgb(190, 130, 255),
        exec: Rgb(80, 240, 150),
        match_bg: Rgb(255, 224, 64),
        match_fg: Rgb(14, 11, 26),
        bar_bg: Rgb(24, 17, 44),
        ok: Rgb(80, 240, 150),
        warn: Rgb(255, 214, 64),
        error: Rgb(255, 84, 104),
        git_modified: Rgb(255, 214, 64),
        git_added: Rgb(80, 240, 150),
        git_deleted: Rgb(255, 84, 104),
        git_untracked: Rgb(0, 214, 240),
        git_renamed: Rgb(190, 130, 255),
        border_type: BorderType::Double,
        syn_keyword: Rgb(255, 64, 160),
        syn_string: Rgb(255, 224, 64),
        syn_comment: Rgb(100, 94, 148),
        syn_number: Rgb(190, 130, 255),
        syn_function: Rgb(0, 214, 240),
        syn_type: Rgb(80, 240, 150),
        syn_constant: Rgb(255, 140, 70),
        syn_key: Rgb(0, 214, 240),
        syn_variable: Rgb(255, 150, 210),
    }
}
