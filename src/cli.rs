use std::path::PathBuf;

use clap::Parser;

use crate::{config, input::BINDINGS, theme::Theme};

/// Command-line arguments.
///
/// The theme is a plain positional argument so that `flux "Nordic Dark"`,
/// `flux cyberpunk` and even `flux nordic dark` all work.
#[derive(Debug, Parser)]
#[command(
    name = "flux",
    version,
    about = "Flux: a modern, keyboard-first terminal file manager",
    after_help = help_text()
)]
pub struct Cli {
    /// Theme for this session, e.g. "Modern Minimal", "Nordic Dark", Cyberpunk
    #[arg(value_name = "THEME", num_args = 0..)]
    pub theme: Vec<String>,

    /// Directory to open (defaults to the current directory)
    #[arg(short, long, value_name = "DIR")]
    pub dir: Option<PathBuf>,

    /// Print the available themes and exit
    #[arg(long)]
    pub list_themes: bool,
}

impl Cli {
    /// The requested theme name, if any argument was given.
    pub fn requested_theme(&self) -> Option<String> {
        let joined = self.theme.join(" ");
        let joined = joined.trim();
        (!joined.is_empty()).then(|| joined.to_string())
    }

    /// `flux help` / `flux h` print the help instead of failing as an unknown theme.
    pub fn wants_help(&self) -> bool {
        matches!(
            self.requested_theme()
                .as_deref()
                .map(str::to_lowercase)
                .as_deref(),
            Some("help" | "h" | "?")
        )
    }
}

/// Everything Flux can do, shown by `flux -h` and `flux --help`.
/// The key list comes from the same table as the in-app help (`?`).
pub fn help_text() -> String {
    let mut out = String::new();
    out.push_str("Examples:\n");
    for (cmd, what) in [
        (
            "flux",
            "open the current directory with the configured theme",
        ),
        (
            "flux \"Nordic Dark\"",
            "open with a theme (this session only)",
        ),
        ("flux Cyberpunk", "theme names are case-insensitive"),
        ("flux nordic dark", "quotes are optional"),
        ("flux -d ~/projects", "open a specific directory"),
        ("flux --list-themes", "list available themes"),
        ("flux -h", "show this help"),
    ] {
        out.push_str(&format!("  {cmd:<24}{what}\n"));
    }

    out.push_str(&format!("\nThemes: {}\n", Theme::names().join(", ")));

    out.push_str("\nKeys inside Flux (press ? there for the same list):\n");
    for (key, desc) in BINDINGS {
        if key.is_empty() {
            out.push_str(&format!("\n  {desc}\n"));
        } else {
            out.push_str(&format!("    {key:<22}{desc}\n"));
        }
    }

    out.push_str("\nFiles:\n");
    let dir = config::config_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "~/.config/flux".to_string());
    out.push_str(&format!(
        "  {dir}/config.toml     default theme, hidden files, preview, git\n"
    ));
    out.push_str(&format!("  {dir}/bookmarks.toml  saved bookmarks\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_args_means_no_theme() {
        let cli = Cli::try_parse_from(["flux"]).unwrap();
        assert_eq!(cli.requested_theme(), None);
    }

    #[test]
    fn quoted_theme() {
        let cli = Cli::try_parse_from(["flux", "Nordic Dark"]).unwrap();
        assert_eq!(cli.requested_theme().as_deref(), Some("Nordic Dark"));
    }

    #[test]
    fn unquoted_multiword_theme() {
        let cli = Cli::try_parse_from(["flux", "nordic", "dark"]).unwrap();
        assert_eq!(cli.requested_theme().as_deref(), Some("nordic dark"));
    }

    #[test]
    fn dir_flag() {
        let cli = Cli::try_parse_from(["flux", "--dir", "/tmp", "cyberpunk"]).unwrap();
        assert_eq!(cli.dir.as_deref(), Some(std::path::Path::new("/tmp")));
        assert_eq!(cli.requested_theme().as_deref(), Some("cyberpunk"));
    }

    #[test]
    fn plain_help_words_are_recognised() {
        for word in ["h", "help", "HELP"] {
            assert!(Cli::try_parse_from(["flux", word]).unwrap().wants_help());
        }
        assert!(!Cli::try_parse_from(["flux", "cyberpunk"])
            .unwrap()
            .wants_help());
    }

    #[test]
    fn help_text_lists_themes_keys_and_files() {
        let text = help_text();
        for needle in [
            "Cyberpunk",
            "Bulk rename",
            "Ctrl+T",
            "config.toml",
            "flux -h",
            "Quit",
        ] {
            assert!(text.contains(needle), "help is missing {needle:?}");
        }
    }

    #[test]
    fn dash_h_prints_the_full_help() {
        use clap::CommandFactory;
        let err = Cli::command()
            .try_get_matches_from(["flux", "-h"])
            .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
        let shown = err.to_string();
        assert!(
            shown.contains("Bulk rename") && shown.contains("Nordic Dark"),
            "{shown}"
        );
    }
}
