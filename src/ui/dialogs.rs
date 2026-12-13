//! Modal dialogs drawn over the main layout.

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
    Frame,
};

use super::text::{pad_right, sanitize, truncate_right};
use crate::{
    app::{
        BookmarkState, BulkField, BulkState, ConfirmState, InputKind, InputState, MessageState,
        TextInput,
    },
    filesystem::{bulk::ItemStatus, navigation::display_path},
    input::BINDINGS,
    theme::Theme,
};

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width.saturating_sub(2)).max(1);
    let h = h.min(area.height.saturating_sub(2)).max(1);
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

/// Clear the area, draw the frame, return the inner rectangle.
fn open(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    color: ratatui::style::Color,
) -> Rect {
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(theme.border_type)
        .border_style(Style::new().fg(color).bg(theme.bg))
        .style(theme.base())
        .title(Span::styled(
            format!(" {title} "),
            Style::new()
                .fg(color)
                .bg(theme.bg)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

fn hint(theme: &Theme, text: &str) -> Line<'static> {
    Line::styled(format!(" {text}"), theme.dim_style())
}

/// One text field with a visible cursor, scrolled horizontally to keep the cursor in view.
fn field_line(
    theme: &Theme,
    label: &str,
    input: &TextInput,
    active: bool,
    field_w: usize,
) -> Line<'static> {
    let chars: Vec<char> = input.value.chars().collect();
    let room = field_w.saturating_sub(1).max(1);
    let start = input.cursor.saturating_sub(room);
    let end = (start + room + 1).min(chars.len().max(input.cursor + 1));
    let shown: Vec<char> = (start..end)
        .map(|i| chars.get(i).copied().unwrap_or(' '))
        .collect();
    let cursor_at = input.cursor - start;

    let text_style = Style::new().fg(theme.fg).bg(theme.bg);
    let cursor_style = Style::new().fg(theme.bg).bg(theme.fg);
    let mut spans = vec![Span::styled(
        format!(" {} ", pad_right(label, 9)),
        if active {
            theme.accent_style()
        } else {
            theme.dim_style()
        },
    )];
    for (i, c) in shown.iter().enumerate() {
        let c = if c.is_control() { '?' } else { *c };
        if i == cursor_at && active {
            spans.push(Span::styled(c.to_string(), cursor_style));
        } else {
            spans.push(Span::styled(c.to_string(), text_style));
        }
    }
    Line::from(spans)
}

pub fn input(frame: &mut Frame, screen: Rect, theme: &Theme, state: &InputState) {
    let (title, label) = match &state.kind {
        InputKind::Rename(_) => ("Rename", "New name"),
        InputKind::NewFile => ("New file", "Name"),
        InputKind::NewDir => ("New directory", "Name"),
    };
    let area = centered(screen, 64, 6);
    let inner = open(frame, area, theme, title, theme.accent);
    let field_w = (inner.width as usize).saturating_sub(11);
    let mut lines = vec![
        Line::raw(""),
        field_line(theme, label, &state.input, true, field_w),
    ];
    lines.push(match &state.error {
        Some(err) => Line::styled(
            format!(
                " {}",
                truncate_right(&sanitize(err), inner.width as usize - 2)
            ),
            Style::new().fg(theme.error),
        ),
        None => Line::raw(""),
    });
    lines.push(hint(theme, "Enter confirm   Esc cancel"));
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn confirm(frame: &mut Frame, screen: Rect, theme: &Theme, state: &ConfirmState) {
    let h = state.lines.len() as u16 + 6;
    let area = centered(screen, 70, h);
    let inner = open(frame, area, theme, "Delete", theme.error);
    let mut lines = vec![
        Line::styled(
            format!(" Permanently delete {} item(s)?", state.paths.len()),
            Style::new().fg(theme.warn).add_modifier(Modifier::BOLD),
        ),
        hint(theme, "This cannot be undone."),
        Line::raw(""),
    ];
    for line in &state.lines {
        lines.push(Line::styled(
            format!(
                " {}",
                truncate_right(&sanitize(line), inner.width as usize - 2)
            ),
            theme.base(),
        ));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(vec![
        Span::styled(
            " y",
            Style::new().fg(theme.error).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" delete    ", theme.dim_style()),
        Span::styled("n / Esc", Style::new().fg(theme.accent)),
        Span::styled(" cancel", theme.dim_style()),
    ]));
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn bookmarks(
    frame: &mut Frame,
    screen: Rect,
    theme: &Theme,
    state: &BookmarkState,
    paths: &[std::path::PathBuf],
) {
    let h = (paths.len() as u16).clamp(1, 14) + 4;
    let area = centered(screen, 70, h);
    let inner = open(frame, area, theme, "Bookmarks", theme.accent);
    let list_area = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        inner.height.saturating_sub(2),
    );
    if paths.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                hint(theme, "No bookmarks yet."),
                hint(theme, "Press a to bookmark the current directory."),
            ]),
            inner,
        );
        return;
    }
    let items: Vec<ListItem> = paths
        .iter()
        .map(|p| {
            ListItem::new(Line::styled(
                format!(
                    " {}",
                    truncate_right(&sanitize(&display_path(p)), inner.width as usize - 2)
                ),
                theme.base(),
            ))
        })
        .collect();
    let mut list_state = ListState::default().with_selected(Some(state.cursor));
    frame.render_stateful_widget(
        List::new(items).highlight_style(theme.cursor_style(true)),
        list_area,
        &mut list_state,
    );
    let hint_area = Rect::new(
        inner.x,
        inner.y + inner.height.saturating_sub(1),
        inner.width,
        1,
    );
    frame.render_widget(
        Paragraph::new(hint(
            theme,
            "Enter go   a add current   d remove   Esc close",
        )),
        hint_area,
    );
}

pub fn bulk(frame: &mut Frame, screen: Rect, theme: &Theme, state: &mut BulkState) {
    let area = centered(screen, 100, screen.height.saturating_sub(4).min(26));
    let inner = open(frame, area, theme, "Bulk rename", theme.accent);
    let field_w = (inner.width as usize).saturating_sub(11);
    let errors = crate::filesystem::bulk::error_count(&state.items);
    let changes = crate::filesystem::bulk::change_count(&state.items);

    let mut head = vec![
        field_line(
            theme,
            "Find",
            &state.find,
            state.field == BulkField::Find,
            field_w,
        ),
        field_line(
            theme,
            "Replace",
            &state.replace,
            state.field == BulkField::Replace,
            field_w,
        ),
        hint(
            theme,
            "Empty Find: Replace is the whole new name. Tokens: {n} {n:3} {name} {ext}",
        ),
    ];
    let summary = if errors > 0 {
        Line::styled(
            format!(" {changes} to rename, {errors} problem(s): fix them to apply"),
            Style::new().fg(theme.error),
        )
    } else if changes == 0 {
        hint(theme, "No changes yet. Type in Find / Replace.")
    } else {
        Line::styled(
            format!(" {changes} item(s) will be renamed. Enter applies."),
            Style::new().fg(theme.ok),
        )
    };
    head.push(summary);
    let head_h = head.len() as u16;
    frame.render_widget(
        Paragraph::new(head),
        Rect::new(inner.x, inner.y, inner.width, head_h.min(inner.height)),
    );

    let list_h = inner.height.saturating_sub(head_h + 1) as usize;
    let col = (inner.width as usize).saturating_sub(7) / 2;
    let rows: Vec<Line> = state
        .items
        .iter()
        .skip(state.scroll)
        .take(list_h)
        .map(|item| {
            let old = pad_right(&truncate_right(&sanitize(&item.old_name), col), col);
            let (new_color, note) = match &item.status {
                ItemStatus::Unchanged => (theme.dim, String::new()),
                ItemStatus::Ready => (theme.ok, String::new()),
                ItemStatus::Invalid(why) | ItemStatus::Conflict(why) => {
                    (theme.error, format!("  ({why})"))
                }
            };
            let new_w = col + note.len().min(col);
            let new_text =
                truncate_right(&format!("{}{note}", sanitize(&item.new_name)), new_w + 10);
            Line::from(vec![
                Span::styled(format!(" {old}"), theme.dim_style()),
                Span::styled(" → ", theme.dim_style()),
                Span::styled(new_text, Style::new().fg(new_color)),
            ])
        })
        .collect();
    frame.render_widget(
        Paragraph::new(rows),
        Rect::new(inner.x, inner.y + head_h, inner.width, list_h as u16),
    );
    let footer = Rect::new(
        inner.x,
        inner.y + inner.height.saturating_sub(1),
        inner.width,
        1,
    );
    frame.render_widget(
        Paragraph::new(hint(
            theme,
            "Tab switch field   Enter apply   PgUp/PgDn scroll   Esc cancel",
        )),
        footer,
    );
}

pub fn help(frame: &mut Frame, screen: Rect, theme: &Theme, scroll: &mut u16) {
    let mut lines: Vec<Line> = Vec::new();
    for (key, desc) in BINDINGS {
        if key.is_empty() {
            if !lines.is_empty() {
                lines.push(Line::raw(""));
            }
            lines.push(Line::styled(
                format!(" {desc}"),
                Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
            ));
        } else {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("   {}", pad_right(key, 22)),
                    Style::new().fg(theme.fg),
                ),
                Span::styled((*desc).to_string(), theme.dim_style()),
            ]));
        }
    }
    let area = centered(screen, 78, lines.len() as u16 + 2);
    let inner = open(frame, area, theme, "Help", theme.accent);
    let max = lines.len().saturating_sub(inner.height as usize);
    *scroll = (*scroll).min(max as u16);
    frame.render_widget(Paragraph::new(lines).scroll((*scroll, 0)), inner);
}

pub fn message(frame: &mut Frame, screen: Rect, theme: &Theme, state: &MessageState) {
    let h = (state.lines.len() as u16).min(16) + 4;
    let area = centered(screen, 90, h);
    let color = if state.is_error {
        theme.error
    } else {
        theme.accent
    };
    let inner = open(frame, area, theme, &state.title, color);
    let room = inner.height.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = state
        .lines
        .iter()
        .take(room)
        .map(|l| {
            Line::styled(
                format!(
                    " {}",
                    truncate_right(&sanitize(l), inner.width as usize - 2)
                ),
                theme.base(),
            )
        })
        .collect();
    if state.lines.len() > room {
        lines.push(hint(
            theme,
            &format!("… and {} more", state.lines.len() - room),
        ));
    }
    lines.push(Line::raw(""));
    lines.push(hint(theme, "Press any key to close"));
    frame.render_widget(Paragraph::new(lines), inner);
}
