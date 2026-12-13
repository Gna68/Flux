//! Header, status bar and footer.

use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

use super::text::{sanitize, truncate_left, width};
use crate::{
    app::{App, ClipOp, Focus, InputKind, Mode},
    filesystem::navigation::display_path,
};

pub fn header(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let mut left = vec![Span::styled(
        " FLUX",
        Style::new()
            .fg(theme.accent)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD),
    )];
    if app.tabs.len() > 1 {
        left.push(Span::styled("  ", theme.base()));
        for (i, tab) in app.tabs.iter().enumerate() {
            let label = format!(" {} {} ", i + 1, truncate_left(&sanitize(&tab.label()), 12));
            let style = if i == app.active {
                Style::new().fg(theme.fg).bg(theme.selection_bg)
            } else {
                theme.dim_style()
            };
            left.push(Span::styled(label, style));
        }
    }
    let left = Line::from(left);
    let right = Line::styled(format!("{} ", theme.name), theme.dim_style());

    let parts = Layout::horizontal([
        Constraint::Length(left.width() as u16),
        Constraint::Min(0),
        Constraint::Length(right.width() as u16),
    ])
    .split(area);

    frame.render_widget(Paragraph::new(left).style(theme.base()), parts[0]);
    let path = sanitize(&display_path(&app.tab().cwd));
    let path = truncate_left(&path, parts[1].width.saturating_sub(2) as usize);
    frame.render_widget(
        Paragraph::new(Line::styled(path, theme.base())).alignment(Alignment::Center),
        parts[1],
    );
    frame.render_widget(Paragraph::new(right).alignment(Alignment::Right), parts[2]);
}

pub fn status_bar(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let tab = app.tab();
    let mut spans = vec![Span::styled(
        format!(" {} items", tab.visible.len()),
        Style::new().fg(theme.fg).bg(theme.bar_bg),
    )];
    if !tab.selected.is_empty() {
        spans.push(Span::styled(
            format!("  {} selected", tab.selected.len()),
            Style::new().fg(theme.marked).bg(theme.bar_bg),
        ));
    }
    if !tab.filter.is_empty() {
        spans.push(Span::styled(
            format!("  /{}", sanitize(&tab.filter)),
            Style::new().fg(theme.accent).bg(theme.bar_bg),
        ));
    }
    if let Some(branch) = tab.git.as_ref().and_then(|g| g.branch.as_ref()) {
        spans.push(Span::styled(
            format!("  git:{}", sanitize(branch)),
            Style::new().fg(theme.dim).bg(theme.bar_bg),
        ));
    }
    if let Some(clip) = &app.clipboard {
        let verb = match clip.op {
            ClipOp::Copy => "copy",
            ClipOp::Move => "move",
        };
        spans.push(Span::styled(
            format!("  clipboard: {} to {verb}", clip.paths.len()),
            Style::new().fg(theme.dim).bg(theme.bar_bg),
        ));
    }
    if let Some(status) = &app.status {
        spans.push(Span::styled(
            format!("  {}", sanitize(&status.text)),
            Style::new()
                .fg(theme.level_color(status.level))
                .bg(theme.bar_bg),
        ));
    }

    let label = format!(" {} ", mode_label(app));
    let parts = Layout::horizontal([Constraint::Min(0), Constraint::Length(width(&label) as u16)])
        .split(area);
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(theme.bar_style()),
        parts[0],
    );
    frame.render_widget(
        Paragraph::new(Line::styled(
            label,
            Style::new()
                .fg(theme.bg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        parts[1],
    );
}

fn mode_label(app: &App) -> &'static str {
    match &app.mode {
        Mode::Normal if app.focus == Focus::Preview => "PREVIEW",
        Mode::Normal => "NORMAL",
        Mode::Search => "SEARCH",
        Mode::Input(state) => match state.kind {
            InputKind::Rename(_) => "RENAME",
            InputKind::NewFile => "NEW FILE",
            InputKind::NewDir => "NEW DIR",
        },
        Mode::Confirm(_) => "CONFIRM",
        Mode::Bookmarks(_) => "BOOKMARKS",
        Mode::Bulk(_) => "BULK RENAME",
        Mode::Help { .. } => "HELP",
        Mode::Message(_) => "MESSAGE",
    }
}

/// Hints ordered by importance: narrow terminals drop them from the end.
fn hints(app: &App) -> &'static [(&'static str, &'static str)] {
    match &app.mode {
        Mode::Normal if app.focus == Focus::Preview => &[
            ("↑↓", "Scroll"),
            ("PgUp/PgDn", "Page"),
            ("Tab/Esc", "Back to files"),
        ],
        Mode::Normal => &[
            ("↑↓", "Navigate"),
            ("Enter", "Open"),
            ("⌫", "Back"),
            ("Space", "Select"),
            ("/", "Search"),
            ("?", "Help"),
            ("q", "Quit"),
            ("c/m/p", "Copy/Move/Paste"),
            ("r", "Rename"),
            ("d", "Delete"),
            ("o", "Open with"),
            ("b", "Bookmarks"),
        ],
        Mode::Search => &[
            ("type", "Filter"),
            ("↑↓", "Move"),
            ("Enter", "Keep"),
            ("Esc", "Clear"),
        ],
        Mode::Input(_) => &[("Enter", "Confirm"), ("Esc", "Cancel"), ("←→", "Cursor")],
        Mode::Confirm(_) => &[("y", "Delete"), ("n/Esc", "Cancel")],
        Mode::Bookmarks(_) => &[
            ("Enter", "Go"),
            ("a", "Add current"),
            ("d", "Remove"),
            ("Esc", "Close"),
        ],
        Mode::Bulk(_) => &[
            ("Tab", "Switch field"),
            ("Enter", "Apply"),
            ("PgUp/PgDn", "Scroll"),
            ("Esc", "Cancel"),
        ],
        Mode::Help { .. } => &[("↑↓", "Scroll"), ("Esc", "Close")],
        Mode::Message(_) => &[("any key", "Close")],
    }
}

pub fn footer(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let avail = area.width as usize;
    let mut spans = vec![Span::raw(" ")];
    let mut used = 1;
    for (key, label) in hints(app) {
        let need = width(key) + 1 + width(label) + 2;
        if used + need > avail {
            break;
        }
        spans.push(Span::styled(
            (*key).to_string(),
            Style::new().fg(theme.accent).bg(theme.bg),
        ));
        spans.push(Span::styled(format!(" {label}  "), theme.dim_style()));
        used += need;
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(theme.base()), area);
}
