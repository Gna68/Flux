//! Rendering. Pure functions of [`App`] state; no filesystem access here.

mod chrome;
mod dialogs;
mod panels;
pub mod text;

use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    text::Line,
    widgets::{Block, Paragraph},
    Frame,
};

use crate::app::{App, Areas, Focus, LayoutPrefs, Mode};

pub const MIN_WIDTH: u16 = 40;
pub const MIN_HEIGHT: u16 = 8;

/// Where each panel goes. `None` means the panel is hidden at this size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Columns {
    pub parent: Option<Rect>,
    pub files: Rect,
    pub preview: Option<Rect>,
}

/// Responsive three-column layout; the widths come from `prefs` (adjustable at runtime):
/// * >= 100 columns: parent | files | preview
/// * 60..100: files | preview (the parent column is hidden)
/// * below 60: files only
pub fn columns(area: Rect, show_preview: bool, prefs: &LayoutPrefs) -> Columns {
    let w = area.width;
    let split = |parts: &[u16]| {
        Layout::horizontal(parts.iter().map(|p| Constraint::Percentage(*p))).split(area)
    };
    if w >= 100 {
        if show_preview {
            let c = split(&[prefs.parent_pct, prefs.files_pct, prefs.preview_pct()]);
            Columns {
                parent: Some(c[0]),
                files: c[1],
                preview: Some(c[2]),
            }
        } else {
            let c = split(&[prefs.parent_pct, 100 - prefs.parent_pct]);
            Columns {
                parent: Some(c[0]),
                files: c[1],
                preview: None,
            }
        }
    } else if w >= 60 && show_preview {
        let share = (u32::from(prefs.files_pct) * 100
            / u32::from(prefs.files_pct + prefs.preview_pct()))
        .clamp(25, 75) as u16;
        let c = split(&[share, 100 - share]);
        Columns {
            parent: None,
            files: c[0],
            preview: Some(c[1]),
        }
    } else {
        Columns {
            parent: None,
            files: area,
            preview: None,
        }
    }
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.size();
    app.overlay.wanted = None;
    frame.render_widget(Block::default().style(app.theme.base()), area);

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = Paragraph::new(vec![
            Line::from("Terminal too small"),
            Line::from(format!(
                "need {MIN_WIDTH}x{MIN_HEIGHT}, have {}x{}",
                area.width, area.height
            )),
        ])
        .alignment(Alignment::Center)
        .style(app.theme.dim_style());
        let y = area.y + area.height / 2;
        frame.render_widget(
            msg,
            Rect::new(area.x, y.saturating_sub(1), area.width, 2.min(area.height)),
        );
        return;
    }

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(area);

    chrome::header(frame, rows[0], app);

    let cols = columns(rows[1], app.config.interface.show_preview, &app.layout);
    app.areas = Some(Areas {
        body: rows[1],
        columns: cols,
    });
    if cols.preview.is_none() && app.focus == Focus::Preview {
        app.focus = Focus::Files;
    }
    if let Some(parent) = cols.parent {
        panels::parent(frame, parent, app);
    }
    panels::files(frame, cols.files, app);
    if let Some(preview) = cols.preview {
        panels::preview(frame, preview, app);
    }

    chrome::status_bar(frame, rows[2], app);
    chrome::footer(frame, rows[3], app);

    match &mut app.mode {
        Mode::Normal | Mode::Search => {}
        Mode::Input(state) => dialogs::input(frame, area, &app.theme, state),
        Mode::Confirm(state) => dialogs::confirm(frame, area, &app.theme, state),
        Mode::Bookmarks(state) => {
            dialogs::bookmarks(frame, area, &app.theme, state, &app.bookmarks.paths)
        }
        Mode::Bulk(state) => dialogs::bulk(frame, area, &app.theme, state),
        Mode::Help { scroll } => dialogs::help(frame, area, &app.theme, scroll),
        Mode::Message(state) => dialogs::message(frame, area, &app.theme, state),
    }
    // A terminal image would be drawn on top of any dialog, so hide it while one is open.
    if !matches!(app.mode, Mode::Normal | Mode::Search) {
        app.overlay.wanted = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_adapts_to_width() {
        let prefs = LayoutPrefs::default();
        let wide = columns(Rect::new(0, 0, 120, 30), true, &prefs);
        assert!(wide.parent.is_some() && wide.preview.is_some());

        let medium = columns(Rect::new(0, 0, 80, 30), true, &prefs);
        assert!(medium.parent.is_none() && medium.preview.is_some());

        let narrow = columns(Rect::new(0, 0, 50, 30), true, &prefs);
        assert!(narrow.parent.is_none() && narrow.preview.is_none());
        assert_eq!(narrow.files.width, 50);

        let no_preview = columns(Rect::new(0, 0, 120, 30), false, &prefs);
        assert!(no_preview.parent.is_some() && no_preview.preview.is_none());
    }

    #[test]
    fn widths_follow_the_preferences() {
        let area = Rect::new(0, 0, 200, 30);
        let default = columns(area, true, &LayoutPrefs::default());
        let wider = columns(
            area,
            true,
            &LayoutPrefs {
                parent_pct: 20,
                files_pct: 50,
            },
        );
        assert!(wider.files.width > default.files.width);
        assert!(wider.preview.unwrap().width < default.preview.unwrap().width);
        let total: u16 = [wider.parent.unwrap(), wider.files, wider.preview.unwrap()]
            .iter()
            .map(|r| r.width)
            .sum();
        assert_eq!(total, 200, "columns tile the whole body");
    }
}
