//! Keyboard handling. One handler per mode; every handler returns the mode to
//! switch to (`None` means "leave `app.mode` as the app methods left it").

use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::app::{
    App, BookmarkState, BulkField, BulkState, ClipOp, ConfirmState, Drag, Focus, InputState,
    MessageState, Mode,
};

/// Single source of truth for the help dialog. An empty key marks a section title.
pub const BINDINGS: &[(&str, &str)] = &[
    ("", "Navigation"),
    ("↑ / k   ↓ / j", "Move cursor"),
    ("Enter / l / →", "Open directory (file: focus preview)"),
    ("Backspace / h / ←", "Go to parent directory"),
    ("Home / g   End / G", "First / last item"),
    ("PgUp / PgDn", "Move one page"),
    ("Tab", "Focus preview and back (scroll with ↑↓)"),
    ("", "Selection and search"),
    ("Space", "Select item and move down"),
    ("a", "Select all / none"),
    ("/", "Search (case-insensitive filter)"),
    ("Esc", "Clear search, then selection"),
    ("", "Files"),
    ("c / m", "Copy / move selection (or item) to clipboard"),
    ("p", "Paste clipboard into this directory"),
    ("r", "Rename item"),
    ("R", "Bulk rename selected items"),
    (
        "d / Delete",
        "Delete selection (or item), with confirmation",
    ),
    ("n / N", "New file / new directory"),
    ("o", "Open with the default application (xdg-open)"),
    ("", "View"),
    (".", "Toggle hidden files"),
    ("s / S", "Cycle sort key / reverse order"),
    ("T", "Cycle theme (this session only)"),
    ("i / I", "Toggle icons / cycle image protocol"),
    ("< / >", "Narrow / widen the files column"),
    ("{ / }", "Narrow / widen the parent column"),
    ("=", "Reset column widths"),
    (
        "Mouse",
        "Drag a column border to resize; click selects; wheel scrolls",
    ),
    ("F5 / Ctrl+R", "Reload directory"),
    ("", "Tabs and bookmarks"),
    ("Ctrl+T / Ctrl+W", "New tab / close tab"),
    ("] / [", "Next / previous tab"),
    ("b", "Open bookmarks"),
    ("B", "Bookmark current directory"),
    ("", "General"),
    ("?", "This help"),
    ("q / Ctrl+C", "Quit"),
];

pub fn handle_key(app: &mut App, key: KeyEvent) {
    if key.kind == KeyEventKind::Release {
        return;
    }
    app.dirty = true;
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }
    let mode = std::mem::replace(&mut app.mode, Mode::Normal);
    let next = match mode {
        Mode::Normal => {
            normal(app, key);
            None
        }
        Mode::Search => search(app, key),
        Mode::Input(state) => input(app, state, key),
        Mode::Confirm(state) => confirm(app, state, key),
        Mode::Bookmarks(state) => bookmarks(app, state, key),
        Mode::Bulk(state) => bulk(app, state, key),
        Mode::Help { scroll } => help(scroll, key),
        Mode::Message(state) => message(state, key),
    };
    if let Some(mode) = next {
        app.mode = mode;
    }
}

fn normal(app: &mut App, key: KeyEvent) {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        match key.code {
            KeyCode::Char('t') => app.new_tab(),
            KeyCode::Char('w') => app.close_tab(),
            KeyCode::Char('r') => app.refresh(),
            _ => {}
        }
        return;
    }
    if app.focus == Focus::Preview && preview_key(app, key) {
        return;
    }
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Esc => app.escape(),
        KeyCode::Up | KeyCode::Char('k') => app.move_cursor(-1),
        KeyCode::Down | KeyCode::Char('j') => app.move_cursor(1),
        KeyCode::PageUp => app.move_cursor(-(app.page_size() as isize)),
        KeyCode::PageDown => app.move_cursor(app.page_size() as isize),
        KeyCode::Home | KeyCode::Char('g') => app.cursor_to(false),
        KeyCode::End | KeyCode::Char('G') => app.cursor_to(true),
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => app.enter(),
        KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Left => app.go_parent(),
        KeyCode::Char(' ') => app.toggle_select(),
        KeyCode::Char('a') => app.toggle_select_all(),
        KeyCode::Char('/') => app.mode = Mode::Search,
        KeyCode::Char('c') => app.yank(ClipOp::Copy),
        KeyCode::Char('m') => app.yank(ClipOp::Move),
        KeyCode::Char('p') => app.paste(),
        KeyCode::Char('r') => app.begin_rename(),
        KeyCode::Char('R') => app.begin_bulk(),
        KeyCode::Char('d') | KeyCode::Delete => app.begin_delete(),
        KeyCode::Char('n') => app.begin_new(false),
        KeyCode::Char('N') => app.begin_new(true),
        KeyCode::Tab => app.toggle_focus(),
        KeyCode::Char(']') => app.next_tab(),
        KeyCode::Char('[') => app.prev_tab(),
        KeyCode::Char('b') => app.mode = Mode::Bookmarks(BookmarkState { cursor: 0 }),
        KeyCode::Char('B') => app.add_bookmark(),
        KeyCode::Char('.') => app.toggle_hidden(),
        KeyCode::Char('s') => app.cycle_sort(),
        KeyCode::Char('S') => app.toggle_reverse(),
        KeyCode::Char('T') => app.cycle_theme(),
        KeyCode::Char('o') => app.open_external(),
        KeyCode::Char('i') => app.toggle_icons(),
        KeyCode::Char('I') => app.cycle_protocol(),
        KeyCode::Char('<') => app.resize_files(-2),
        KeyCode::Char('>') => app.resize_files(2),
        KeyCode::Char('{') => app.resize_parent(-2),
        KeyCode::Char('}') => app.resize_parent(2),
        KeyCode::Char('=') => app.reset_layout(),
        KeyCode::F(5) => app.refresh(),
        KeyCode::Char('?') => app.mode = Mode::Help { scroll: 0 },
        _ => {}
    }
}

/// Keys while the preview panel has focus. Returns false to fall through to normal handling.
fn preview_key(app: &mut App, key: KeyEvent) -> bool {
    let page = app.page_size() as i32;
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => app.scroll_preview(-1),
        KeyCode::Down | KeyCode::Char('j') => app.scroll_preview(1),
        KeyCode::PageUp => app.scroll_preview(-page),
        KeyCode::PageDown => app.scroll_preview(page),
        KeyCode::Home | KeyCode::Char('g') => app.preview_scroll = 0,
        KeyCode::End | KeyCode::Char('G') => app.preview_scroll = u16::MAX,
        KeyCode::Tab | KeyCode::Esc | KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace => {
            app.focus = Focus::Files;
        }
        _ => return false,
    }
    true
}

fn search(app: &mut App, key: KeyEvent) -> Option<Mode> {
    let plain = !key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Esc => {
            app.set_filter(String::new());
            None
        }
        KeyCode::Enter => None,
        KeyCode::Backspace => {
            let mut filter = app.tab().filter.clone();
            filter.pop();
            app.set_filter(filter);
            Some(Mode::Search)
        }
        KeyCode::Up => {
            app.move_cursor(-1);
            Some(Mode::Search)
        }
        KeyCode::Down => {
            app.move_cursor(1);
            Some(Mode::Search)
        }
        KeyCode::Char(c) if plain && !c.is_control() => {
            let mut filter = app.tab().filter.clone();
            filter.push(c);
            app.set_filter(filter);
            Some(Mode::Search)
        }
        _ => Some(Mode::Search),
    }
}

fn input(app: &mut App, mut state: InputState, key: KeyEvent) -> Option<Mode> {
    match key.code {
        KeyCode::Esc => None,
        KeyCode::Enter => {
            if app.submit_input(&mut state) {
                None
            } else {
                Some(Mode::Input(state))
            }
        }
        _ => {
            if state.input.handle_key(&key) {
                state.error = None;
            }
            Some(Mode::Input(state))
        }
    }
}

fn confirm(app: &mut App, state: ConfirmState, key: KeyEvent) -> Option<Mode> {
    match key.code {
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            app.confirm_delete(&state.paths);
            None
        }
        KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => None,
        _ => Some(Mode::Confirm(state)),
    }
}

fn bookmarks(app: &mut App, mut state: BookmarkState, key: KeyEvent) -> Option<Mode> {
    let count = app.bookmarks.paths.len();
    match key.code {
        KeyCode::Esc | KeyCode::Char('b') | KeyCode::Char('q') => return None,
        KeyCode::Up | KeyCode::Char('k') => state.cursor = state.cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => {
            state.cursor = (state.cursor + 1).min(count.saturating_sub(1));
        }
        KeyCode::Enter => {
            if app.goto_bookmark(state.cursor) {
                return None;
            }
        }
        KeyCode::Char('d') | KeyCode::Delete => {
            app.remove_bookmark(state.cursor);
            state.cursor = state
                .cursor
                .min(app.bookmarks.paths.len().saturating_sub(1));
        }
        KeyCode::Char('a') => app.add_bookmark(),
        _ => {}
    }
    Some(Mode::Bookmarks(state))
}

fn bulk(app: &mut App, mut state: Box<BulkState>, key: KeyEvent) -> Option<Mode> {
    match key.code {
        KeyCode::Esc => None,
        KeyCode::Enter => {
            if app.bulk_apply(&state) {
                None
            } else {
                Some(Mode::Bulk(state))
            }
        }
        KeyCode::Tab | KeyCode::BackTab | KeyCode::Up | KeyCode::Down => {
            state.field = match state.field {
                BulkField::Find => BulkField::Replace,
                BulkField::Replace => BulkField::Find,
            };
            Some(Mode::Bulk(state))
        }
        KeyCode::PageUp => {
            state.scroll = state.scroll.saturating_sub(5);
            Some(Mode::Bulk(state))
        }
        KeyCode::PageDown => {
            state.scroll = (state.scroll + 5).min(state.items.len().saturating_sub(1));
            Some(Mode::Bulk(state))
        }
        _ => {
            let field = match state.field {
                BulkField::Find => &mut state.find,
                BulkField::Replace => &mut state.replace,
            };
            if field.handle_key(&key) {
                app.bulk_update(&mut state);
            }
            Some(Mode::Bulk(state))
        }
    }
}

fn help(scroll: u16, key: KeyEvent) -> Option<Mode> {
    let scroll = match key.code {
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') | KeyCode::Enter => return None,
        KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => scroll.saturating_add(1),
        KeyCode::PageUp => scroll.saturating_sub(10),
        KeyCode::PageDown => scroll.saturating_add(10),
        KeyCode::Home => 0,
        _ => scroll,
    };
    Some(Mode::Help { scroll })
}

fn message(_state: MessageState, _key: KeyEvent) -> Option<Mode> {
    None // any key closes the message
}

// ---- mouse --------------------------------------------------------------------------

fn contains(rect: ratatui::layout::Rect, column: u16, row: u16) -> bool {
    column >= rect.x && column < rect.x + rect.width && row >= rect.y && row < rect.y + rect.height
}

/// Is the pointer on one of the two border cells between a pair of columns?
fn on_border(boundary_x: u16, column: u16) -> bool {
    column == boundary_x || column + 1 == boundary_x
}

fn border_at(app: &App, column: u16, row: u16) -> Option<Drag> {
    let areas = app.areas?;
    if row < areas.body.y || row >= areas.body.y + areas.body.height {
        return None;
    }
    let cols = areas.columns;
    if cols.parent.is_some() && on_border(cols.files.x, column) {
        return Some(Drag::ParentBorder);
    }
    match cols.preview {
        Some(preview) if on_border(preview.x, column) => Some(Drag::PreviewBorder),
        _ => None,
    }
}

pub fn handle_mouse(app: &mut App, event: MouseEvent) {
    if matches!(event.kind, MouseEventKind::Moved) {
        return;
    }
    app.dirty = true;
    if !matches!(app.mode, Mode::Normal) {
        return;
    }
    let (column, row) = (event.column, event.row);
    match event.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            if let Some(drag) = border_at(app, column, row) {
                app.drag = Some(drag);
                return;
            }
            let Some(areas) = app.areas else { return };
            if contains(areas.columns.files, column, row) {
                app.focus = Focus::Files;
                let top = areas.columns.files.y + 1; // inside the border
                if row >= top {
                    let index = app.tab().scroll + usize::from(row - top);
                    app.set_cursor(index);
                }
            } else if areas
                .columns
                .preview
                .is_some_and(|p| contains(p, column, row))
            {
                app.focus = Focus::Preview;
            }
        }
        MouseEventKind::Drag(MouseButton::Left) if app.drag.is_some() => app.drag_to(column),
        MouseEventKind::Up(MouseButton::Left) => {
            app.drag = None;
        }
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
            let step: i32 = if event.kind == MouseEventKind::ScrollUp {
                -3
            } else {
                3
            };
            let over_preview = app
                .areas
                .and_then(|a| a.columns.preview)
                .is_some_and(|p| contains(p, column, row));
            if over_preview {
                app.scroll_preview(step);
            } else {
                app.move_cursor(step as isize);
            }
        }
        _ => {}
    }
}
