use ratatui::{style::Color::Rgb, widgets::BorderType};

use super::Theme;

/// Deep blue-gray with cool frost accents and rounded borders; calm, low contrast.
pub fn theme() -> Theme {
    Theme {
        name: "Nordic Dark",
        bg: Rgb(24, 34, 54),
        fg: Rgb(216, 222, 233),
        dim: Rgb(104, 118, 142),
        border: Rgb(48, 64, 92),
        accent: Rgb(136, 192, 208),
        selection_bg: Rgb(58, 74, 104),
        selection_bg_dim: Rgb(40, 52, 74),
        marked: Rgb(235, 203, 139),
        dir: Rgb(129, 161, 193),
        symlink: Rgb(180, 142, 173),
        exec: Rgb(163, 190, 140),
        match_bg: Rgb(94, 84, 56),
        match_fg: Rgb(235, 203, 139),
        bar_bg: Rgb(32, 44, 68),
        ok: Rgb(163, 190, 140),
        warn: Rgb(235, 203, 139),
        error: Rgb(191, 97, 106),
        git_modified: Rgb(235, 203, 139),
        git_added: Rgb(163, 190, 140),
        git_deleted: Rgb(191, 97, 106),
        git_untracked: Rgb(143, 188, 187),
        git_renamed: Rgb(180, 142, 173),
        border_type: BorderType::Rounded,
        syn_keyword: Rgb(129, 161, 193),
        syn_string: Rgb(163, 190, 140),
        syn_comment: Rgb(97, 110, 136),
        syn_number: Rgb(180, 142, 173),
        syn_function: Rgb(136, 192, 208),
        syn_type: Rgb(143, 188, 187),
        syn_constant: Rgb(208, 135, 112),
        syn_key: Rgb(136, 192, 208),
        syn_variable: Rgb(229, 233, 240),
    }
}
