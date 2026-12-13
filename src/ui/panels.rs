//! The three panels: parent, files and preview.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

use super::text::{pad_right, sanitize, truncate_right, width};
use crate::{
    app::{App, Focus, ImageView},
    filesystem::{
        format::{format_mode, format_time, human_size},
        navigation::Entry,
        preview::{Body, Meta, MAX_PREVIEW_BYTES, MAX_PREVIEW_LINES},
        search::find_match,
        syntax::{Kind, Token},
    },
    git::{GitInfo, GitStatus},
    icons,
    media::{CellImage, Overlay, Rendered},
    theme::Theme,
};

fn panel_block<'a>(theme: &Theme, title: Line<'a>, active: bool) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(theme.border_type)
        .border_style(theme.border_style(active))
        .style(theme.base())
        .title(title)
}

fn title<'a>(theme: &Theme, text: &'a str, extra: Option<String>, active: bool) -> Line<'a> {
    let mut spans = vec![Span::styled(format!(" {text} "), theme.title_style(active))];
    if let Some(extra) = extra {
        spans.push(Span::styled(format!("{extra} "), theme.dim_style()));
    }
    Line::from(spans)
}

/// First visible row so that `cursor` stays inside a window of `height` rows.
pub fn window(len: usize, cursor: usize, height: usize, previous: usize) -> usize {
    if height == 0 || len == 0 {
        return 0;
    }
    let mut start = previous.min(len - 1);
    if cursor < start {
        start = cursor;
    } else if cursor >= start + height {
        start = cursor + 1 - height;
    }
    // Never leave blank rows at the bottom when the list could fill the panel.
    start.min(len.saturating_sub(height))
}

fn name_style(theme: &Theme, e: &Entry) -> Style {
    let color = if e.hidden {
        theme.dim
    } else if e.is_dir {
        theme.dir
    } else if e.is_symlink {
        theme.symlink
    } else if e.executable {
        theme.exec
    } else {
        theme.fg
    };
    let style = Style::new().fg(color);
    if e.is_dir && !e.hidden {
        style.add_modifier(Modifier::BOLD)
    } else {
        style
    }
}

/// `ls -F` style marker. With icons the icon already says what the entry is.
fn suffix(e: &Entry, icons: bool) -> &'static str {
    if icons {
        ""
    } else if e.is_symlink {
        "@"
    } else if e.is_dir {
        "/"
    } else if e.executable {
        "*"
    } else {
        ""
    }
}

/// The icon span for an entry: `"<glyph> "`, two cells wide.
fn icon_span(
    theme: &Theme,
    name: &str,
    is_dir: bool,
    is_symlink: bool,
    executable: bool,
) -> Span<'static> {
    let icon = icons::icon_for(name, is_dir, is_symlink, executable);
    let color = match icon.rgb {
        Some((r, g, b)) => Color::Rgb(r, g, b),
        None if is_dir => theme.dir,
        None => theme.dim,
    };
    Span::styled(format!("{} ", icon.glyph), Style::new().fg(color))
}

// ---- parent -------------------------------------------------------------------

pub fn parent(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let block = panel_block(theme, title(theme, "PARENT", None, false), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let tab = app.tab();
    let current = tab
        .cwd
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let rows: Vec<&Entry> = tab
        .parent_entries
        .iter()
        .filter(|e| app.show_hidden || !e.hidden || Some(&e.name) == current.as_ref())
        .collect();
    if rows.is_empty() {
        return;
    }
    let cursor = rows
        .iter()
        .position(|e| Some(&e.name) == current.as_ref())
        .unwrap_or(0);
    let height = inner.height as usize;
    let start = window(
        rows.len(),
        cursor,
        height,
        cursor.saturating_sub(height / 2),
    );
    let name_w = (inner.width as usize).saturating_sub(if app.icons { 3 } else { 1 });
    let items: Vec<ListItem> = rows
        .iter()
        .skip(start)
        .take(height)
        .map(|e| {
            let text = truncate_right(
                &format!("{}{}", sanitize(&e.name), suffix(e, app.icons)),
                name_w,
            );
            let mut spans = vec![Span::raw(" ")];
            if app.icons {
                spans.push(icon_span(
                    theme,
                    &e.name,
                    e.is_dir,
                    e.is_symlink,
                    e.executable,
                ));
            }
            spans.push(Span::styled(text, name_style(theme, e)));
            ListItem::new(Line::from(spans))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(cursor - start));
    frame.render_stateful_widget(
        List::new(items).highlight_style(theme.cursor_style(false)),
        inner,
        &mut state,
    );
}

// ---- files --------------------------------------------------------------------

pub fn files(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Focus::Files;
    let show_git = app.config.interface.show_git_status;
    let icons_on = app.icons;
    let theme = &app.theme;
    let tab = &mut app.tabs[app.active];

    let sort_note = format!(
        "· {}{}",
        tab.sort.label(),
        if tab.reverse { " (reversed)" } else { "" }
    );
    let block = panel_block(
        theme,
        title(theme, "FILES", Some(sort_note), focused),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let height = inner.height as usize;
    app.page_height = height;
    if tab.visible.is_empty() {
        let text = if tab.filter.is_empty() {
            "(empty)"
        } else {
            "(no matches)"
        };
        frame.render_widget(
            Paragraph::new(Line::styled(format!(" {text}"), theme.dim_style())),
            inner,
        );
        return;
    }

    tab.scroll = window(tab.visible.len(), tab.cursor, height, tab.scroll);
    let inner_w = inner.width as usize;
    let size_w = if inner_w >= 34 { 8 } else { 0 };
    let git_w = if show_git { 2 } else { 0 };
    let icon_w = if icons_on { 2 } else { 0 };
    let name_w = inner_w.saturating_sub(2 + icon_w + git_w + size_w).max(1);

    let ctx = RowContext {
        theme,
        name_w,
        size_w,
        show_git,
        icons: icons_on,
        git: tab.git.as_ref(),
        filter: &tab.filter,
    };
    let items: Vec<ListItem> = tab
        .visible
        .iter()
        .skip(tab.scroll)
        .take(height)
        .map(|&i| {
            let e = &tab.entries[i];
            file_row(e, &ctx, tab.selected.contains(&e.path))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(tab.cursor - tab.scroll));
    frame.render_stateful_widget(
        List::new(items).highlight_style(theme.cursor_style(focused)),
        inner,
        &mut state,
    );
}

/// Everything a row needs besides the entry itself.
struct RowContext<'a> {
    theme: &'a Theme,
    name_w: usize,
    size_w: usize,
    show_git: bool,
    icons: bool,
    git: Option<&'a GitInfo>,
    filter: &'a str,
}

fn file_row<'a>(e: &Entry, ctx: &RowContext<'_>, selected: bool) -> ListItem<'a> {
    let RowContext {
        theme,
        name_w,
        size_w,
        show_git,
        icons: icons_on,
        git,
        filter,
    } = *ctx;
    let style = name_style(theme, e);
    let display = truncate_right(
        &format!("{}{}", sanitize(&e.name), suffix(e, icons_on)),
        name_w,
    );
    let mut spans = vec![if selected {
        Span::styled("● ", Style::new().fg(theme.marked))
    } else {
        Span::raw("  ")
    }];
    if icons_on {
        spans.push(icon_span(
            theme,
            &e.name,
            e.is_dir,
            e.is_symlink,
            e.executable,
        ));
    }

    match find_match(&display, filter) {
        Some((a, b)) => {
            spans.push(Span::styled(display[..a].to_string(), style));
            spans.push(Span::styled(
                display[a..b].to_string(),
                Style::new().fg(theme.match_fg).bg(theme.match_bg),
            ));
            spans.push(Span::styled(display[b..].to_string(), style));
        }
        None => spans.push(Span::styled(display.clone(), style)),
    }
    spans.push(Span::raw(
        " ".repeat(name_w.saturating_sub(width(&display))),
    ));

    if show_git {
        // The column is always reserved so names do not shift when git data arrives.
        let (symbol, color) = match git {
            Some(git) => match git.status_for(&e.name) {
                Some(status) => (status.symbol(), git_color(theme, status)),
                None if e.is_dir && git.dir_has_changes(&e.name) => ('•', theme.git_modified),
                None => (' ', theme.fg),
            },
            None => (' ', theme.fg),
        };
        spans.push(Span::styled(format!(" {symbol}"), Style::new().fg(color)));
    }
    if size_w > 0 {
        let size = if e.is_dir {
            String::new()
        } else {
            human_size(e.size)
        };
        spans.push(Span::styled(
            format!(" {size:>7}"),
            Style::new().fg(theme.dim),
        ));
    }
    ListItem::new(Line::from(spans))
}

fn git_color(theme: &Theme, status: GitStatus) -> Color {
    match status {
        GitStatus::Modified => theme.git_modified,
        GitStatus::Added => theme.git_added,
        GitStatus::Deleted => theme.git_deleted,
        GitStatus::Renamed => theme.git_renamed,
        GitStatus::Untracked => theme.git_untracked,
        GitStatus::Conflicted => theme.error,
    }
}

// ---- preview --------------------------------------------------------------------

/// What `preview` needs to know about an image once the borrows on the app are released.
struct ImageJob {
    path: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    width: u32,
    height: u32,
}

pub fn preview(frame: &mut Frame, area: Rect, app: &mut App) {
    let focused = app.focus == Focus::Preview;
    let block = panel_block(
        &app.theme,
        title(&app.theme, "PREVIEW", None, focused),
        focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    // Collect everything that borrows `app`, then let go of it.
    let (meta_lines, image_job) = {
        let theme = &app.theme;
        let tab = app.tab();
        let (Some(entry), Some((_, pv))) = (tab.current(), app.preview.as_ref()) else {
            frame.render_widget(
                Paragraph::new(Line::styled(" Nothing selected", theme.dim_style())),
                inner,
            );
            return;
        };
        let git_status = tab.git.as_ref().and_then(|g| g.status_for(&entry.name));
        let mut lines = vec![Line::styled(
            format!(
                " {}",
                truncate_right(
                    &sanitize(&entry.name),
                    (inner.width as usize).saturating_sub(1)
                )
            ),
            Style::new().fg(theme.fg).add_modifier(Modifier::BOLD),
        )];
        if let Some(meta) = &pv.meta {
            lines.extend(meta_lines_for(
                theme,
                meta,
                git_status,
                inner.width as usize,
            ));
        }
        let job = match &pv.body {
            Body::Image { width, height } => Some(ImageJob {
                path: entry.path.clone(),
                modified: entry.modified,
                width: *width,
                height: *height,
            }),
            _ => None,
        };
        (lines, job)
    };

    let meta_h = (meta_lines.len() as u16 + 1).min(inner.height.saturating_sub(2).max(1));
    let mut meta_lines = meta_lines;
    meta_lines.truncate(meta_h.saturating_sub(1) as usize);
    let split = Rect::new(inner.x, inner.y, inner.width, meta_h.min(inner.height));
    frame.render_widget(Paragraph::new(meta_lines), split);
    let body_area = Rect::new(
        inner.x,
        inner.y + split.height,
        inner.width,
        inner.height - split.height,
    );

    if let Some(job) = image_job {
        draw_image(frame, body_area, app, &job);
        return;
    }

    let theme = &app.theme;
    let Some((_, pv)) = app.preview.as_ref() else {
        return;
    };
    let mut lines: Vec<Line> = Vec::new();
    match &pv.body {
        Body::Text {
            lines: text,
            tokens,
            truncated,
        } => {
            let digits = text.len().max(1).to_string().len();
            for (i, line) in text.iter().enumerate() {
                let mut spans = vec![Span::styled(
                    format!(" {:>digits$} │ ", i + 1),
                    theme.dim_style(),
                )];
                spans.extend(syntax_spans(
                    theme,
                    line,
                    tokens.get(i).map_or(&[], Vec::as_slice),
                ));
                lines.push(Line::from(spans));
            }
            if *truncated {
                lines.push(Line::styled(
                    format!(
                        " … preview limited to {} KiB / {} lines",
                        MAX_PREVIEW_BYTES / 1024,
                        MAX_PREVIEW_LINES
                    ),
                    theme.dim_style(),
                ));
            }
        }
        Body::Binary => {
            lines.push(Line::styled(" Binary file", Style::new().fg(theme.warn)));
            lines.push(Line::styled(" Contents are not shown.", theme.dim_style()));
        }
        Body::Image { .. } => {}
        Body::Dir {
            names,
            total,
            capped,
        } => {
            let plus = if *capped { "+" } else { "" };
            lines.push(Line::styled(
                format!(" {total}{plus} items"),
                theme.dim_style(),
            ));
            for (name, is_dir) in names {
                let style = Style::new().fg(if *is_dir { theme.dir } else { theme.fg });
                let mut spans = vec![Span::raw(" ")];
                if app.icons {
                    spans.push(icon_span(theme, name, *is_dir, false, false));
                }
                let suffix = if *is_dir && !app.icons { "/" } else { "" };
                spans.push(Span::styled(format!("{}{suffix}", sanitize(name)), style));
                lines.push(Line::from(spans));
            }
        }
        Body::Message(text) => {
            lines.push(Line::styled(
                format!(" {}", sanitize(text)),
                theme.dim_style(),
            ));
        }
    }

    let max_scroll = lines.len().saturating_sub(body_area.height as usize);
    let scroll = (app.preview_scroll as usize).min(max_scroll);
    app.preview_scroll = scroll as u16;
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), body_area);
}

fn center(area: Rect, cols: u16, rows: u16) -> Rect {
    let w = cols.min(area.width);
    let h = rows.min(area.height);
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

fn draw_image(frame: &mut Frame, area: Rect, app: &mut App, job: &ImageJob) {
    let view = app.image_view(&job.path, job.modified, area);
    let theme = &app.theme;
    let note = |lines: Vec<Line<'static>>, frame: &mut Frame| {
        frame.render_widget(Paragraph::new(lines), area);
    };
    match view {
        ImageView::Off => note(
            vec![
                Line::styled(
                    format!(" Image {}x{} px", job.width, job.height),
                    Style::new().fg(theme.fg),
                ),
                Line::styled(
                    " Image preview is off (press I to change).",
                    theme.dim_style(),
                ),
            ],
            frame,
        ),
        ImageView::Loading => note(
            vec![Line::styled(" Loading image…", theme.dim_style())],
            frame,
        ),
        ImageView::Failed(why) => note(
            vec![
                Line::styled(" Cannot show this image", Style::new().fg(theme.warn)),
                Line::styled(format!(" {}", sanitize(&why)), theme.dim_style()),
            ],
            frame,
        ),
        ImageView::Ready(rendered) => match &*rendered {
            Rendered::Cells(cells) => draw_cells(frame.buffer_mut(), area, cells),
            Rendered::Escape(esc) => {
                // Written to the terminal after the frame, see `OverlayState::present`.
                app.overlay.wanted = Some(Overlay {
                    rect: center(area, esc.cols, esc.rows),
                    image: rendered.clone(),
                });
            }
        },
    }
}

/// Paint a half-block image: each cell shows two pixels via `▀` (top = fg, bottom = bg).
fn draw_cells(buf: &mut Buffer, area: Rect, img: &CellImage) {
    let target = center(area, img.cols, img.rows);
    let cols = img.cols as usize;
    for cy in 0..target.height as usize {
        for cx in 0..target.width as usize {
            let top = img.pixels[cy * 2 * cols + cx];
            let bottom = img.pixels[(cy * 2 + 1) * cols + cx];
            let cell = buf.get_mut(target.x + cx as u16, target.y + cy as u16);
            cell.set_char('▀')
                .set_fg(Color::Rgb(top[0], top[1], top[2]))
                .set_bg(Color::Rgb(bottom[0], bottom[1], bottom[2]));
        }
    }
}

fn meta_lines_for<'a>(
    theme: &Theme,
    meta: &Meta,
    git: Option<GitStatus>,
    width: usize,
) -> Vec<Line<'a>> {
    let row = |label: &str, value: String, color| {
        Line::from(vec![
            Span::styled(format!(" {}", pad_right(label, 11)), theme.dim_style()),
            Span::styled(
                truncate_right(&sanitize(&value), width.saturating_sub(13)),
                Style::new().fg(color),
            ),
        ])
    };
    let mut rows = Vec::new();
    let kind = match &meta.link_target {
        Some(target) => format!("{} → {}", meta.kind, target.display()),
        None => meta.kind.to_string(),
    };
    rows.push(row("Type", kind, theme.fg));
    if let Some(syntax) = meta.syntax {
        rows.push(row("Syntax", syntax.to_string(), theme.accent));
    }
    if let Some((w, h)) = meta.dimensions {
        rows.push(row("Dimensions", format!("{w} x {h} px"), theme.fg));
    }
    if meta.kind == "File" {
        rows.push(row(
            "Size",
            format!("{} ({} bytes)", human_size(meta.size), meta.size),
            theme.fg,
        ));
    }
    if let Some(modified) = meta.modified {
        rows.push(row("Modified", format_time(modified), theme.fg));
    }
    if let Some(mode) = meta.mode {
        rows.push(row(
            "Mode",
            format!("{} ({mode:04o})", format_mode(mode)),
            theme.fg,
        ));
    }
    if let Some(status) = git {
        rows.push(row("Git", format!("{status:?}"), git_color(theme, status)));
    }
    rows
}

fn kind_style(theme: &Theme, kind: Kind) -> Style {
    let (color, italic) = match kind {
        Kind::Keyword => (theme.syn_keyword, false),
        Kind::String => (theme.syn_string, false),
        Kind::Comment => (theme.syn_comment, true),
        Kind::Number => (theme.syn_number, false),
        Kind::Function => (theme.syn_function, false),
        Kind::Type => (theme.syn_type, false),
        Kind::Constant => (theme.syn_constant, false),
        Kind::Key => (theme.syn_key, false),
        Kind::Variable => (theme.syn_variable, false),
    };
    let style = Style::new().fg(color);
    if italic {
        style.add_modifier(Modifier::ITALIC)
    } else {
        style
    }
}

/// Split `line` into coloured spans; text between tokens uses the normal colour.
fn syntax_spans(theme: &Theme, line: &str, tokens: &[Token]) -> Vec<Span<'static>> {
    let plain = Style::new().fg(theme.fg);
    let mut spans = Vec::new();
    let mut pos = 0;
    for token in tokens {
        if let Some(gap) = line.get(pos..token.start).filter(|g| !g.is_empty()) {
            spans.push(Span::styled(gap.to_string(), plain));
        }
        if let Some(text) = line.get(token.start..token.end) {
            spans.push(Span::styled(
                text.to_string(),
                kind_style(theme, token.kind),
            ));
        }
        pos = token.end;
    }
    if let Some(tail) = line.get(pos..).filter(|t| !t.is_empty()) {
        spans.push(Span::styled(tail.to_string(), plain));
    }
    spans
}
