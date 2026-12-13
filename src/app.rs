//! Application state. Rendering lives in `ui`, key handling in `input`;
//! everything here is plain state plus the operations that change it, so it
//! can be tested without a terminal.

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{layout::Rect, style::Color};

use crate::{
    config::{Bookmarks, Config},
    filesystem::{
        bulk::{self, RenameItem},
        navigation::{self, display_path, Entry, SortKey},
        operations::{self, Report},
        preview::{self, Preview},
        search,
    },
    git::{self, GitInfo, GitMsg},
    media::{self, ImageMsg, OverlayState, Protocol, Rendered, Request},
    opener,
    theme::Theme,
    ui::Columns,
};

pub use crate::theme::Level;

/// Which column border is being dragged with the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    ParentBorder,
    PreviewBorder,
}

/// Column widths in percent of the body; the preview gets the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutPrefs {
    pub parent_pct: u16,
    pub files_pct: u16,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        Self {
            parent_pct: 20,
            files_pct: 38,
        }
    }
}

impl LayoutPrefs {
    pub const MIN_PARENT: u16 = 8;
    pub const MAX_PARENT: u16 = 35;
    pub const MIN_COLUMN: u16 = 15;

    pub fn preview_pct(&self) -> u16 {
        100 - self.parent_pct - self.files_pct
    }

    /// Keep every column usable.
    pub fn clamp(&mut self) {
        self.parent_pct = self.parent_pct.clamp(Self::MIN_PARENT, Self::MAX_PARENT);
        let max_files = 100 - self.parent_pct - Self::MIN_COLUMN;
        self.files_pct = self.files_pct.clamp(Self::MIN_COLUMN, max_files);
    }
}

/// Where the panels were drawn last frame (for mouse hit-testing).
#[derive(Debug, Clone, Copy)]
pub struct Areas {
    pub body: Rect,
    pub columns: Columns,
}

/// What the preview panel should show for the current image.
#[derive(Debug, Clone)]
pub enum ImageView {
    Off,
    Loading,
    Failed(String),
    Ready(Arc<Rendered>),
}

const IMAGE_CACHE: usize = 6;
const IMAGE_FAILED_CACHE: usize = 16;
const IMAGE_WORKERS: usize = 2;

pub const STATUS_TTL: Duration = Duration::from_secs(6);
pub const MAX_TABS: usize = 9;
const DELETE_COUNT_CAP: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Files,
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipOp {
    Copy,
    Move,
}

#[derive(Debug, Clone)]
pub struct Clipboard {
    pub op: ClipOp,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub text: String,
    pub level: Level,
    pub at: Instant,
}

// ---- modal state -----------------------------------------------------------

#[derive(Debug)]
pub enum Mode {
    Normal,
    Search,
    Input(InputState),
    Confirm(ConfirmState),
    Bookmarks(BookmarkState),
    Bulk(Box<BulkState>),
    Help { scroll: u16 },
    Message(MessageState),
}

#[derive(Debug, Clone)]
pub enum InputKind {
    Rename(PathBuf),
    NewFile,
    NewDir,
}

#[derive(Debug)]
pub struct InputState {
    pub kind: InputKind,
    pub input: TextInput,
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct ConfirmState {
    pub paths: Vec<PathBuf>,
    pub lines: Vec<String>,
}

#[derive(Debug)]
pub struct BookmarkState {
    pub cursor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkField {
    Find,
    Replace,
}

#[derive(Debug)]
pub struct BulkState {
    pub paths: Vec<PathBuf>,
    pub find: TextInput,
    pub replace: TextInput,
    pub field: BulkField,
    pub items: Vec<RenameItem>,
    pub scroll: usize,
}

#[derive(Debug)]
pub struct MessageState {
    pub title: String,
    pub lines: Vec<String>,
    pub is_error: bool,
}

/// Single-line text editor with a character-based cursor.
#[derive(Debug, Clone, Default)]
pub struct TextInput {
    pub value: String,
    /// Cursor position in characters.
    pub cursor: usize,
}

impl TextInput {
    pub fn new(value: &str) -> Self {
        Self {
            value: value.to_string(),
            cursor: value.chars().count(),
        }
    }

    fn byte_index(&self, chars: usize) -> usize {
        self.value
            .char_indices()
            .nth(chars)
            .map_or(self.value.len(), |(b, _)| b)
    }

    /// Returns true if the text changed.
    pub fn handle_key(&mut self, key: &KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let len = self.value.chars().count();
        match key.code {
            KeyCode::Char('u') if ctrl => {
                let changed = !self.value.is_empty();
                self.value.clear();
                self.cursor = 0;
                changed
            }
            KeyCode::Char(c) if !ctrl && !alt && !c.is_control() => {
                let at = self.byte_index(self.cursor);
                self.value.insert(at, c);
                self.cursor += 1;
                true
            }
            KeyCode::Backspace if self.cursor > 0 => {
                let at = self.byte_index(self.cursor - 1);
                self.value.remove(at);
                self.cursor -= 1;
                true
            }
            KeyCode::Delete if self.cursor < len => {
                let at = self.byte_index(self.cursor);
                self.value.remove(at);
                true
            }
            KeyCode::Left => {
                self.cursor = self.cursor.saturating_sub(1);
                false
            }
            KeyCode::Right => {
                self.cursor = (self.cursor + 1).min(len);
                false
            }
            KeyCode::Home => {
                self.cursor = 0;
                false
            }
            KeyCode::End => {
                self.cursor = len;
                false
            }
            _ => false,
        }
    }
}

// ---- tabs ------------------------------------------------------------------

#[derive(Debug)]
pub struct Tab {
    pub cwd: PathBuf,
    pub entries: Vec<Entry>,
    /// Indices into `entries` that pass the hidden-file and search filters.
    pub visible: Vec<usize>,
    /// Cursor position within `visible`.
    pub cursor: usize,
    /// First visible row of the file list (maintained by the renderer).
    pub scroll: usize,
    pub parent_entries: Vec<Entry>,
    pub filter: String,
    pub selected: HashSet<PathBuf>,
    pub git: Option<GitInfo>,
    pub sort: SortKey,
    pub reverse: bool,
    /// Set when another tab changed the filesystem; reloaded on next switch.
    pub stale: bool,
}

impl Tab {
    pub fn open(cwd: PathBuf, sort: SortKey, reverse: bool, show_hidden: bool) -> io::Result<Tab> {
        let listing = navigation::read_dir(&cwd, sort, reverse)?;
        let mut tab = Tab {
            cwd,
            entries: listing.entries,
            visible: Vec::new(),
            cursor: 0,
            scroll: 0,
            parent_entries: Vec::new(),
            filter: String::new(),
            selected: HashSet::new(),
            git: None,
            sort,
            reverse,
            stale: false,
        };
        tab.load_parent();
        tab.recompute_visible(show_hidden, None);
        Ok(tab)
    }

    fn load_parent(&mut self) {
        self.parent_entries = self
            .cwd
            .parent()
            .and_then(|p| navigation::read_dir(p, SortKey::Name, false).ok())
            .map(|l| l.entries)
            .unwrap_or_default();
    }

    pub fn current(&self) -> Option<&Entry> {
        self.visible.get(self.cursor).map(|&i| &self.entries[i])
    }

    pub fn visible_entries(&self) -> impl Iterator<Item = &Entry> {
        self.visible.iter().map(|&i| &self.entries[i])
    }

    /// Recompute `visible`. The cursor follows `keep` (an entry name) when it
    /// is still present, is clamped when it is not, and goes to the top for `None`.
    pub fn recompute_visible(&mut self, show_hidden: bool, keep: Option<&str>) {
        self.visible = search::filter_indices(&self.entries, &self.filter, show_hidden);
        let last = self.visible.len().saturating_sub(1);
        self.cursor = match keep {
            None => 0,
            Some(name) => self
                .visible
                .iter()
                .position(|&i| self.entries[i].name == name)
                .unwrap_or_else(|| self.cursor.min(last)),
        };
    }

    fn reload(&mut self, show_hidden: bool, keep: Option<&str>) -> io::Result<usize> {
        let listing = navigation::read_dir(&self.cwd, self.sort, self.reverse)?;
        self.entries = listing.entries;
        self.load_parent();
        let existing: HashSet<&PathBuf> = self.entries.iter().map(|e| &e.path).collect();
        self.selected.retain(|p| existing.contains(p));
        self.recompute_visible(show_hidden, keep);
        self.stale = false;
        Ok(listing.unreadable)
    }

    /// Selected entries in listing order, or the cursor entry when nothing is selected.
    pub fn targets(&self) -> Vec<PathBuf> {
        if self.selected.is_empty() {
            return self
                .current()
                .map(|e| vec![e.path.clone()])
                .unwrap_or_default();
        }
        self.entries
            .iter()
            .filter(|e| self.selected.contains(&e.path))
            .map(|e| e.path.clone())
            .collect()
    }

    pub fn label(&self) -> String {
        self.cwd
            .file_name()
            .map_or_else(|| "/".to_string(), |n| n.to_string_lossy().into_owned())
    }
}

// ---- application -----------------------------------------------------------

pub struct App {
    pub config: Config,
    pub theme: Theme,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub mode: Mode,
    pub focus: Focus,
    pub show_hidden: bool,
    pub clipboard: Option<Clipboard>,
    pub bookmarks: Bookmarks,
    pub status: Option<Status>,
    pub preview: Option<(PathBuf, Preview)>,
    pub preview_scroll: u16,
    /// Height of the file list in rows, updated by the renderer.
    pub page_height: usize,
    pub should_quit: bool,
    /// Set whenever something changed that requires a redraw.
    pub dirty: bool,
    pub icons: bool,
    pub protocol: Protocol,
    pub layout: LayoutPrefs,
    pub drag: Option<Drag>,
    pub areas: Option<Areas>,
    /// Pixel size of one terminal cell (best effort).
    pub cell_px: (u16, u16),
    pub overlay: OverlayState,
    image_tx: Sender<ImageMsg>,
    image_rx: Receiver<ImageMsg>,
    image_cache: Vec<(Request, Arc<Rendered>)>,
    image_failed: Vec<(Request, String)>,
    image_inflight: Vec<Request>,
    git_tx: Sender<GitMsg>,
    git_rx: Receiver<GitMsg>,
    git_pending: usize,
}

impl App {
    pub fn new(config: Config, theme: Theme, start: PathBuf, bookmarks: Bookmarks) -> Result<App> {
        let show_hidden = config.general.show_hidden;
        let tab = Tab::open(start.clone(), SortKey::Name, false, show_hidden)
            .with_context(|| format!("cannot open {}", start.display()))?;
        let (git_tx, git_rx) = mpsc::channel();
        let (image_tx, image_rx) = mpsc::channel();
        let icons = config.interface.icons;
        let protocol = media::resolve(&config.interface.image_protocol);
        let mut app = App {
            config,
            theme,
            tabs: vec![tab],
            active: 0,
            mode: Mode::Normal,
            focus: Focus::Files,
            show_hidden,
            clipboard: None,
            bookmarks,
            status: None,
            preview: None,
            preview_scroll: 0,
            page_height: 20,
            should_quit: false,
            dirty: true,
            icons,
            protocol,
            layout: LayoutPrefs::default(),
            drag: None,
            areas: None,
            cell_px: (8, 16),
            overlay: OverlayState::default(),
            image_tx,
            image_rx,
            image_cache: Vec::new(),
            image_failed: Vec::new(),
            image_inflight: Vec::new(),
            git_tx,
            git_rx,
            git_pending: 0,
        };
        app.refresh_cell_px();
        app.request_git();
        Ok(app)
    }

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn git_pending(&self) -> bool {
        self.git_pending > 0
    }

    /// True while an image is being decoded in the background.
    pub fn image_pending(&self) -> bool {
        !self.image_inflight.is_empty()
    }

    pub fn set_status(&mut self, level: Level, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            level,
            at: Instant::now(),
        });
    }

    /// Drop an expired status message. Returns true if one was dropped.
    pub fn expire_status(&mut self) -> bool {
        if self
            .status
            .as_ref()
            .is_some_and(|s| s.at.elapsed() >= STATUS_TTL)
        {
            self.status = None;
            return true;
        }
        false
    }

    fn current_name(&self) -> Option<String> {
        self.tab().current().map(|e| e.name.clone())
    }

    // ---- git ----------------------------------------------------------------

    fn request_git(&mut self) {
        if !self.config.interface.show_git_status {
            return;
        }
        let cwd = self.tab().cwd.clone();
        git::spawn_query(cwd, self.git_tx.clone());
        self.git_pending += 1;
    }

    /// Apply finished git queries. Returns true if anything changed.
    pub fn poll_git(&mut self) -> bool {
        let mut changed = false;
        while let Ok(msg) = self.git_rx.try_recv() {
            self.git_pending = self.git_pending.saturating_sub(1);
            for tab in &mut self.tabs {
                if tab.cwd == msg.cwd {
                    tab.git = msg.info.clone();
                    changed = true;
                }
            }
        }
        changed
    }

    // ---- images -----------------------------------------------------------------

    /// Best-effort cell size in pixels; falls back to a typical 8x16 cell.
    pub fn refresh_cell_px(&mut self) {
        self.cell_px = match crossterm::terminal::window_size() {
            Ok(w) if w.width > 0 && w.height > 0 && w.columns > 0 && w.rows > 0 => {
                ((w.width / w.columns).max(1), (w.height / w.rows).max(1))
            }
            _ => (8, 16),
        };
    }

    /// The terminal changed size: forget what graphics are on screen.
    pub fn on_resize(&mut self) {
        self.refresh_cell_px();
        self.overlay.invalidate();
        self.dirty = true;
    }

    /// Look up (or start rendering) `path` for a preview area of `area` cells.
    pub fn image_view(
        &mut self,
        path: &Path,
        modified: Option<SystemTime>,
        area: Rect,
    ) -> ImageView {
        if self.protocol == Protocol::Off {
            return ImageView::Off;
        }
        if area.width == 0 || area.height == 0 {
            return ImageView::Loading;
        }
        let bg = match self.theme.bg {
            Color::Rgb(r, g, b) => (r, g, b),
            _ => (0, 0, 0),
        };
        let request = Request {
            path: path.to_path_buf(),
            modified,
            protocol: self.protocol,
            cols: area.width,
            rows: area.height,
            cell_px: self.cell_px,
            bg,
        };
        if let Some((_, hit)) = self.image_cache.iter().find(|(k, _)| *k == request) {
            return ImageView::Ready(hit.clone());
        }
        if let Some((_, why)) = self.image_failed.iter().find(|(k, _)| *k == request) {
            return ImageView::Failed(why.clone());
        }
        // While a border is being dragged the size changes every frame: wait for the mouse button.
        if self.drag.is_none()
            && !self.image_inflight.contains(&request)
            && self.image_inflight.len() < IMAGE_WORKERS
        {
            self.image_inflight.push(request.clone());
            media::spawn(request, self.image_tx.clone());
        }
        ImageView::Loading
    }

    /// Collect finished renders. Returns true if anything arrived.
    pub fn poll_image(&mut self) -> bool {
        let mut changed = false;
        while let Ok(msg) = self.image_rx.try_recv() {
            self.image_inflight.retain(|r| *r != msg.request);
            match msg.result {
                Ok(rendered) => {
                    if self.image_cache.len() >= IMAGE_CACHE {
                        self.image_cache.remove(0);
                    }
                    self.image_cache.push((msg.request, rendered));
                }
                Err(why) => {
                    if self.image_failed.len() >= IMAGE_FAILED_CACHE {
                        self.image_failed.remove(0);
                    }
                    self.image_failed.push((msg.request, why));
                }
            }
            changed = true;
        }
        changed
    }

    pub fn cycle_protocol(&mut self) {
        self.protocol = self.protocol.next();
        self.overlay.invalidate();
        self.set_status(
            Level::Info,
            format!(
                "Image preview: {} (this session only)",
                self.protocol.label()
            ),
        );
    }

    pub fn toggle_icons(&mut self) {
        self.icons = !self.icons;
        let text = if self.icons { "Icons on" } else { "Icons off" };
        self.set_status(Level::Info, text);
    }

    // ---- open with the default application ------------------------------------------

    pub fn open_external(&mut self) {
        let Some(entry) = self.tab().current() else {
            return;
        };
        let (path, name) = (entry.path.clone(), entry.name.clone());
        let program = self.config.general.opener.clone();
        match opener::open(&program, &path) {
            Ok(()) => self.set_status(Level::Ok, format!("Opening '{name}' with {program}")),
            Err(err) => self.set_status(Level::Error, format!("Cannot run '{program}': {err}")),
        }
    }

    // ---- column layout -------------------------------------------------------------

    /// Move the border between the files and preview columns (`<` / `>`).
    pub fn resize_files(&mut self, delta: i16) {
        self.layout.files_pct = (self.layout.files_pct as i16 + delta).max(0) as u16;
        self.layout.clamp();
        self.dirty = true;
    }

    /// Move the border between the parent and files columns (`{` / `}`).
    pub fn resize_parent(&mut self, delta: i16) {
        self.layout.parent_pct = (self.layout.parent_pct as i16 + delta).max(0) as u16;
        self.layout.clamp();
        self.dirty = true;
    }

    pub fn reset_layout(&mut self) {
        self.layout = LayoutPrefs::default();
        self.set_status(Level::Info, "Column widths reset");
    }

    /// Apply a mouse position (screen column) to the border being dragged.
    pub fn drag_to(&mut self, column: u16) {
        let (Some(drag), Some(areas)) = (self.drag, self.areas) else {
            return;
        };
        let body = areas.body;
        if body.width == 0 {
            return;
        }
        let pct = (u32::from(column.saturating_sub(body.x)) * 100 / u32::from(body.width)) as i32;
        match drag {
            Drag::ParentBorder => self.layout.parent_pct = pct.clamp(0, 100) as u16,
            Drag::PreviewBorder if areas.columns.parent.is_some() => {
                self.layout.files_pct =
                    (pct - i32::from(self.layout.parent_pct)).clamp(0, 100) as u16;
            }
            Drag::PreviewBorder => {
                // Two-column mode: the cursor position is the files share of the whole width.
                let span = 100 - i32::from(self.layout.parent_pct);
                self.layout.files_pct = (pct * span / 100).clamp(0, 100) as u16;
            }
        }
        self.layout.clamp();
        self.dirty = true;
    }

    // ---- directory navigation ----------------------------------------------

    /// Change the active tab to `path`. On failure the tab is left untouched.
    pub fn open_dir(&mut self, path: PathBuf, keep: Option<String>) -> bool {
        let (sort, reverse, hidden) = (self.tab().sort, self.tab().reverse, self.show_hidden);
        match navigation::read_dir(&path, sort, reverse) {
            Err(err) => {
                self.set_status(
                    Level::Error,
                    format!("{}: {}", display_path(&path), io_text(&err)),
                );
                false
            }
            Ok(listing) => {
                let unreadable = listing.unreadable;
                let tab = self.tab_mut();
                tab.cwd = path;
                tab.entries = listing.entries;
                tab.filter.clear();
                tab.selected.clear();
                tab.git = None;
                tab.stale = false;
                tab.load_parent();
                tab.recompute_visible(hidden, keep.as_deref());
                self.preview = None;
                self.preview_scroll = 0;
                self.focus = Focus::Files;
                if unreadable > 0 {
                    self.set_status(
                        Level::Warn,
                        format!("{unreadable} entries could not be read"),
                    );
                }
                self.request_git();
                true
            }
        }
    }

    /// Enter the directory under the cursor; for files, focus the preview.
    pub fn enter(&mut self) {
        let Some(entry) = self.tab().current() else {
            return;
        };
        if entry.is_dir {
            let path = entry.path.clone();
            self.open_dir(path, None);
        } else {
            self.toggle_focus();
        }
    }

    pub fn go_parent(&mut self) {
        let cwd = self.tab().cwd.clone();
        match cwd.parent() {
            Some(parent) => {
                let name = cwd.file_name().map(|n| n.to_string_lossy().into_owned());
                self.open_dir(parent.to_path_buf(), name);
            }
            None => self.set_status(Level::Info, "Already at the filesystem root"),
        }
    }

    /// Reload the active tab. `keep` is the entry name to leave the cursor on.
    pub fn reload_active(&mut self, keep: Option<String>) {
        let hidden = self.show_hidden;
        match self.tab_mut().reload(hidden, keep.as_deref()) {
            Ok(_) => {
                self.preview = None;
                self.request_git();
            }
            Err(err) => {
                // The directory vanished or became unreadable: fall back to an ancestor.
                let cwd = self.tab().cwd.clone();
                let fallback = cwd
                    .ancestors()
                    .skip(1)
                    .find(|a| navigation::read_dir(a, SortKey::Name, false).is_ok())
                    .map(Path::to_path_buf);
                self.set_status(
                    Level::Warn,
                    format!("{}: {}", display_path(&cwd), io_text(&err)),
                );
                if let Some(path) = fallback {
                    self.open_dir(path, None);
                }
            }
        }
    }

    pub fn refresh(&mut self) {
        let keep = self.current_name();
        self.reload_active(keep);
        self.set_status(Level::Info, "Refreshed");
    }

    fn mark_all_stale(&mut self) {
        for tab in &mut self.tabs {
            tab.stale = true;
        }
    }

    // ---- cursor, selection, filter --------------------------------------------

    pub fn move_cursor(&mut self, delta: isize) {
        let tab = self.tab_mut();
        if tab.visible.is_empty() {
            return;
        }
        let last = tab.visible.len() - 1;
        let next = (tab.cursor as isize + delta).clamp(0, last as isize) as usize;
        if next != tab.cursor {
            tab.cursor = next;
            self.preview_scroll = 0;
        }
    }

    pub fn cursor_to(&mut self, bottom: bool) {
        let target = if bottom {
            self.tab().visible.len().saturating_sub(1)
        } else {
            0
        };
        let tab = self.tab_mut();
        if tab.cursor != target {
            tab.cursor = target;
            self.preview_scroll = 0;
        }
    }

    /// Put the cursor on visible row `index` (used by mouse clicks).
    pub fn set_cursor(&mut self, index: usize) {
        let tab = self.tab_mut();
        if index < tab.visible.len() && index != tab.cursor {
            tab.cursor = index;
            self.preview_scroll = 0;
        }
    }

    pub fn page_size(&self) -> usize {
        self.page_height.saturating_sub(1).max(1)
    }

    pub fn toggle_select(&mut self) {
        let Some(path) = self.tab().current().map(|e| e.path.clone()) else {
            return;
        };
        let tab = self.tab_mut();
        if !tab.selected.remove(&path) {
            tab.selected.insert(path);
        }
        self.move_cursor(1);
    }

    pub fn toggle_select_all(&mut self) {
        let tab = self.tab_mut();
        let paths: Vec<PathBuf> = tab.visible_entries().map(|e| e.path.clone()).collect();
        if paths.is_empty() {
            return;
        }
        if paths.iter().all(|p| tab.selected.contains(p)) {
            for p in &paths {
                tab.selected.remove(p);
            }
        } else {
            tab.selected.extend(paths);
        }
    }

    /// Esc in normal mode: clear the filter first, then the selection.
    pub fn escape(&mut self) {
        if self.focus == Focus::Preview {
            self.focus = Focus::Files;
        } else if !self.tab().filter.is_empty() {
            self.set_filter(String::new());
        } else {
            self.tab_mut().selected.clear();
        }
    }

    pub fn set_filter(&mut self, filter: String) {
        let hidden = self.show_hidden;
        let tab = self.tab_mut();
        tab.filter = filter;
        tab.recompute_visible(hidden, None);
        self.preview_scroll = 0;
    }

    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        let hidden = self.show_hidden;
        let keep = self.current_name();
        let active = self.active;
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let name = if i == active {
                keep.clone()
            } else {
                tab.current().map(|e| e.name.clone())
            };
            tab.recompute_visible(hidden, name.as_deref());
        }
        let text = if hidden {
            "Showing hidden files"
        } else {
            "Hiding hidden files"
        };
        self.set_status(Level::Info, text);
    }

    pub fn cycle_sort(&mut self) {
        let next = self.tab().sort.next();
        self.tab_mut().sort = next;
        let keep = self.current_name();
        self.reload_active(keep);
        self.set_status(Level::Info, format!("Sorted by {}", next.label()));
    }

    pub fn toggle_reverse(&mut self) {
        let reverse = !self.tab().reverse;
        self.tab_mut().reverse = reverse;
        let keep = self.current_name();
        self.reload_active(keep);
        let text = if reverse {
            "Reverse order"
        } else {
            "Normal order"
        };
        self.set_status(Level::Info, text);
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        let name = self.theme.name;
        self.set_status(Level::Info, format!("Theme: {name} (this session only)"));
    }

    // ---- preview --------------------------------------------------------------

    pub fn toggle_focus(&mut self) {
        if !self.config.interface.show_preview {
            self.set_status(Level::Info, "Preview is disabled in the config");
            return;
        }
        self.focus = match self.focus {
            Focus::Files => Focus::Preview,
            Focus::Preview => Focus::Files,
        };
    }

    pub fn scroll_preview(&mut self, delta: i32) {
        let next = (i32::from(self.preview_scroll) + delta).clamp(0, i32::from(u16::MAX));
        self.preview_scroll = next as u16;
    }

    /// Make sure the cached preview matches the entry under the cursor.
    pub fn refresh_preview(&mut self) {
        if !self.config.interface.show_preview {
            return;
        }
        let Some(path) = self.tab().current().map(|e| e.path.clone()) else {
            self.preview = None;
            return;
        };
        if self.preview.as_ref().map(|(p, _)| p) != Some(&path) {
            let built = preview::build(&path);
            self.preview = Some((path, built));
        }
    }

    // ---- clipboard (copy / move / paste) -----------------------------------

    pub fn yank(&mut self, op: ClipOp) {
        let paths = self.tab().targets();
        if paths.is_empty() {
            self.set_status(Level::Info, "Nothing to copy");
            return;
        }
        let verb = if op == ClipOp::Copy { "copy" } else { "move" };
        let count = paths.len();
        self.clipboard = Some(Clipboard { op, paths });
        self.tab_mut().selected.clear();
        self.set_status(
            Level::Info,
            format!("{count} item(s) ready to {verb}: open the destination and press p"),
        );
    }

    pub fn paste(&mut self) {
        let Some(clip) = self.clipboard.clone() else {
            self.set_status(
                Level::Info,
                "Clipboard is empty (use c to copy or m to move)",
            );
            return;
        };
        let dst = self.tab().cwd.clone();
        let (verb, report) = match clip.op {
            ClipOp::Copy => ("Copied", operations::copy_many(&clip.paths, &dst)),
            ClipOp::Move => ("Moved", operations::move_many(&clip.paths, &dst)),
        };
        if clip.op == ClipOp::Move {
            self.clipboard = None;
        }
        self.finish_operation(verb, &report);
    }

    /// Common tail of every batch operation: refresh views, report the outcome.
    fn finish_operation(&mut self, verb: &str, report: &Report) {
        self.mark_all_stale();
        let keep = report
            .done
            .first()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .or_else(|| self.current_name());
        self.tab_mut().selected.clear();
        self.reload_active(keep);
        let done = report.done.len();
        if report.is_ok() {
            self.set_status(Level::Ok, format!("{verb} {done} item(s)"));
        } else {
            let failed = report.failed.len();
            self.set_status(Level::Warn, format!("{verb} {done}, {failed} failed"));
            let lines = report
                .failed
                .iter()
                .map(|(name, why)| format!("{name}: {why}"))
                .collect();
            self.mode = Mode::Message(MessageState {
                title: format!("{verb} {done} item(s), {failed} failed"),
                lines,
                is_error: true,
            });
        }
    }

    // ---- create / rename ------------------------------------------------------

    pub fn begin_new(&mut self, dir: bool) {
        self.mode = Mode::Input(InputState {
            kind: if dir {
                InputKind::NewDir
            } else {
                InputKind::NewFile
            },
            input: TextInput::default(),
            error: None,
        });
    }

    pub fn begin_rename(&mut self) {
        let Some(entry) = self.tab().current() else {
            return;
        };
        self.mode = Mode::Input(InputState {
            kind: InputKind::Rename(entry.path.clone()),
            input: TextInput::new(&entry.name),
            error: None,
        });
    }

    /// Run the pending input action. Returns true when the dialog should close.
    pub fn submit_input(&mut self, state: &mut InputState) -> bool {
        let name = state.input.value.clone();
        let dir = self.tab().cwd.clone();
        let result = match &state.kind {
            InputKind::Rename(path) => {
                if path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy() == name)
                {
                    self.set_status(Level::Info, "Name unchanged");
                    return true;
                }
                operations::rename(path, &name)
            }
            InputKind::NewFile => operations::create_file(&dir, &name),
            InputKind::NewDir => operations::create_dir(&dir, &name),
        };
        match result {
            Ok(path) => {
                let verb = match state.kind {
                    InputKind::Rename(_) => "Renamed to",
                    InputKind::NewFile => "Created file",
                    InputKind::NewDir => "Created directory",
                };
                self.mark_all_stale();
                self.reload_active(path.file_name().map(|n| n.to_string_lossy().into_owned()));
                self.set_status(Level::Ok, format!("{verb} '{name}'"));
                true
            }
            Err(err) => {
                state.error = Some(err.to_string());
                false
            }
        }
    }

    // ---- delete -----------------------------------------------------------------

    pub fn begin_delete(&mut self) {
        let paths = self.tab().targets();
        if paths.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        for path in &paths {
            if let Err(err) = operations::check_deletable(path) {
                self.set_status(Level::Error, err.to_string());
                return;
            }
        }
        for path in paths.iter().take(8) {
            let info = operations::describe_for_delete(path, DELETE_COUNT_CAP);
            lines.push(if info.is_dir && info.items > 0 {
                let plus = if info.capped { "+" } else { "" };
                format!(
                    "{}/  (directory, {}{} items inside)",
                    info.name, info.items, plus
                )
            } else if info.is_dir {
                format!("{}/  (empty directory)", info.name)
            } else {
                info.name
            });
        }
        if paths.len() > 8 {
            lines.push(format!("... and {} more", paths.len() - 8));
        }
        self.mode = Mode::Confirm(ConfirmState { paths, lines });
    }

    pub fn confirm_delete(&mut self, paths: &[PathBuf]) {
        let report = operations::delete_many(paths);
        self.finish_operation("Deleted", &report);
    }

    // ---- bulk rename ------------------------------------------------------------

    pub fn begin_bulk(&mut self) {
        let paths = self.tab().targets_selected_only();
        if paths.is_empty() {
            self.set_status(Level::Info, "Select files with Space first, then press R");
            return;
        }
        let items = bulk::plan(&paths, "", "");
        self.mode = Mode::Bulk(Box::new(BulkState {
            paths,
            find: TextInput::default(),
            replace: TextInput::default(),
            field: BulkField::Find,
            items,
            scroll: 0,
        }));
    }

    pub fn bulk_update(&self, state: &mut BulkState) {
        state.items = bulk::plan(&state.paths, &state.find.value, &state.replace.value);
        state.scroll = state.scroll.min(state.items.len().saturating_sub(1));
    }

    /// Apply the plan. Returns true when the dialog should close.
    pub fn bulk_apply(&mut self, state: &BulkState) -> bool {
        let errors = bulk::error_count(&state.items);
        if errors > 0 {
            self.set_status(
                Level::Error,
                format!("Fix {errors} problem(s) before applying"),
            );
            return false;
        }
        if bulk::change_count(&state.items) == 0 {
            self.set_status(Level::Info, "Nothing to rename");
            return false;
        }
        let report = bulk::apply(&state.items);
        self.finish_operation("Renamed", &report);
        true
    }

    // ---- bookmarks ----------------------------------------------------------------

    pub fn add_bookmark(&mut self) {
        let cwd = self.tab().cwd.clone();
        match self.bookmarks.add(&cwd) {
            Ok(true) => self.set_status(Level::Ok, format!("Bookmarked {}", display_path(&cwd))),
            Ok(false) => self.set_status(Level::Info, "Already bookmarked"),
            Err(err) => self.set_status(Level::Error, format!("Could not save bookmarks: {err}")),
        }
    }

    pub fn remove_bookmark(&mut self, index: usize) {
        match self.bookmarks.remove(index) {
            Ok(Some(path)) => {
                self.set_status(
                    Level::Info,
                    format!("Removed bookmark {}", display_path(&path)),
                );
            }
            Ok(None) => {}
            Err(err) => self.set_status(Level::Error, format!("Could not save bookmarks: {err}")),
        }
    }

    /// Returns true when the jump succeeded.
    pub fn goto_bookmark(&mut self, index: usize) -> bool {
        match self.bookmarks.paths.get(index).cloned() {
            Some(path) => self.open_dir(path, None),
            None => false,
        }
    }

    // ---- tabs -----------------------------------------------------------------------

    pub fn new_tab(&mut self) {
        if self.tabs.len() >= MAX_TABS {
            self.set_status(Level::Warn, format!("At most {MAX_TABS} tabs"));
            return;
        }
        let (cwd, sort, reverse) = {
            let t = self.tab();
            (t.cwd.clone(), t.sort, t.reverse)
        };
        match Tab::open(cwd, sort, reverse, self.show_hidden) {
            Ok(tab) => {
                self.tabs.push(tab);
                self.switch_to(self.tabs.len() - 1);
                self.request_git();
            }
            Err(err) => {
                self.set_status(Level::Error, format!("Cannot open tab: {}", io_text(&err)))
            }
        }
    }

    pub fn close_tab(&mut self) {
        if self.tabs.len() == 1 {
            self.set_status(Level::Info, "Cannot close the last tab (q quits)");
            return;
        }
        self.tabs.remove(self.active);
        let next = self.active.min(self.tabs.len() - 1);
        self.switch_to(next);
    }

    pub fn next_tab(&mut self) {
        let next = (self.active + 1) % self.tabs.len();
        self.switch_to(next);
    }

    pub fn prev_tab(&mut self) {
        let prev = (self.active + self.tabs.len() - 1) % self.tabs.len();
        self.switch_to(prev);
    }

    fn switch_to(&mut self, index: usize) {
        self.active = index;
        self.focus = Focus::Files;
        self.preview = None;
        self.preview_scroll = 0;
        if self.tab().stale {
            let keep = self.current_name();
            self.reload_active(keep);
        }
    }
}

impl Tab {
    /// Only explicitly selected entries (bulk rename never falls back to the cursor).
    pub fn targets_selected_only(&self) -> Vec<PathBuf> {
        self.entries
            .iter()
            .filter(|e| self.selected.contains(&e.path))
            .map(|e| e.path.clone())
            .collect()
    }
}

fn io_text(err: &io::Error) -> String {
    match err.kind() {
        io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        io::ErrorKind::NotFound => "no such directory".to_string(),
        _ => err.to_string(),
    }
}
