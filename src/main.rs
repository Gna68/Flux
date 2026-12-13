use std::{
    io::{self, Stdout},
    panic,
    path::PathBuf,
    time::Duration,
};

use anyhow::{bail, Context, Result};
use clap::{CommandFactory, Parser};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use flux::{
    app::{App, Level},
    cli::Cli,
    config::{self, Bookmarks, Config},
    input,
    theme::Theme,
    ui,
};

fn main() {
    if let Err(err) = real_main() {
        // `{:#}` prints the whole cause chain on one line, without a backtrace.
        eprintln!("flux: {err:#}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let cli = Cli::parse();

    if cli.wants_help() {
        Cli::command().print_help()?;
        return Ok(());
    }

    if cli.list_themes {
        for name in Theme::names() {
            println!("{name}");
        }
        return Ok(());
    }

    let loaded = Config::load();
    let mut warnings = loaded.warnings;
    let config = loaded.config;

    // A theme given on the command line wins over the configured default.
    let theme = match cli.requested_theme() {
        Some(name) => Theme::by_name(&name)?,
        None => Theme::by_name(&config.general.default_theme)?,
    };

    let start = start_dir(&cli)?;
    let bookmarks = match config::bookmarks_path() {
        Some(path) => {
            let (bookmarks, warning) = Bookmarks::load(path);
            warnings.extend(warning);
            bookmarks
        }
        None => Bookmarks::in_memory(),
    };

    let mut app = App::new(config, theme, start, bookmarks)?;
    if let Some(first) = warnings.first() {
        let extra = if warnings.len() > 1 {
            format!(" (+{} more)", warnings.len() - 1)
        } else {
            String::new()
        };
        app.set_status(Level::Warn, format!("{first}{extra}"));
    }

    let mut terminal = init_terminal(app.config.interface.mouse)?;
    install_panic_hook();
    let result = run(&mut terminal, &mut app);
    restore_terminal()?;
    result
}

fn start_dir(cli: &Cli) -> Result<PathBuf> {
    match &cli.dir {
        Some(dir) => {
            let path = std::fs::canonicalize(dir)
                .with_context(|| format!("cannot open directory {}", dir.display()))?;
            if !path.is_dir() {
                bail!("{} is not a directory", dir.display());
            }
            Ok(path)
        }
        None => std::env::current_dir().context("cannot determine the current directory"),
    }
}

fn run(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> Result<()> {
    loop {
        if app.poll_git() || app.poll_image() {
            app.dirty = true;
        }
        if app.expire_status() {
            app.dirty = true;
        }
        if app.dirty {
            app.refresh_preview();
            terminal.draw(|frame| ui::draw(frame, app))?;
            // Pixel-based images (iTerm2, Sixel) live in the cells: wipe and redraw before replacing them.
            if app.overlay.needs_clear() {
                terminal.clear()?;
                terminal.draw(|frame| ui::draw(frame, app))?;
            }
            app.overlay.present(terminal.backend_mut())?;
            app.dirty = false;
        }
        if app.should_quit {
            return Ok(());
        }

        // Sleep as long as possible: idle Flux wakes up only for input.
        let timeout = if app.git_pending() || app.image_pending() {
            Duration::from_millis(100)
        } else if app.status.is_some() {
            Duration::from_millis(500)
        } else {
            Duration::from_secs(30)
        };
        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) => input::handle_key(app, key),
                Event::Mouse(mouse) => input::handle_mouse(app, mouse),
                Event::Resize(..) => app.on_resize(),
                _ => {}
            }
        }
    }
}

fn init_terminal(mouse: bool) -> Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode().context("cannot enable raw mode (is stdin a terminal?)")?;
    let mut stdout = io::stdout();
    if let Err(err) = execute!(stdout, EnterAlternateScreen) {
        let _ = disable_raw_mode();
        return Err(err.into());
    }
    if mouse {
        execute!(stdout, EnableMouseCapture)?;
    }
    Ok(Terminal::new(CrosstermBackend::new(stdout))?)
}

fn restore_terminal() -> Result<()> {
    disable_raw_mode()?;
    // Always safe to send: turns mouse reporting off if it was on.
    execute!(
        io::stdout(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        crossterm::cursor::Show
    )?;
    Ok(())
}

/// Restore the terminal before the default panic message is printed,
/// otherwise it would be swallowed by the alternate screen.
fn install_panic_hook() {
    let original = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = restore_terminal();
        original(info);
    }));
}
