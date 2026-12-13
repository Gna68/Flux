//! Image previews. Decoding and encoding run on a worker thread so a large
//! photo never blocks navigation. Output is either coloured half-block cells
//! (works in every truecolor terminal) or a graphics-protocol escape sequence
//! (Kitty, iTerm2, Sixel) that `present` writes after the frame is drawn.

pub mod encode;

use std::{
    fs,
    io::{self, Cursor, Write},
    path::{Path, PathBuf},
    sync::{mpsc::Sender, Arc},
    thread,
    time::SystemTime,
};

use image::{imageops::FilterType, DynamicImage, ImageFormat, ImageReader, Limits, RgbImage};
use ratatui::layout::Rect;

/// Largest file we will try to decode.
pub const MAX_IMAGE_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ALLOC_BYTES: u64 = 512 * 1024 * 1024;
const MAX_RASTER_PX: u32 = 1400;
const KITTY_IMAGE_ID: u32 = 7001;

// ---- protocol selection ----------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Kitty,
    Iterm,
    Sixel,
    HalfBlocks,
    Off,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Kitty => "kitty",
            Protocol::Iterm => "iterm2",
            Protocol::Sixel => "sixel",
            Protocol::HalfBlocks => "halfblocks",
            Protocol::Off => "off",
        }
    }

    /// Next protocol in the runtime cycle (`I` key).
    pub fn next(self) -> Protocol {
        match self {
            Protocol::Kitty => Protocol::Iterm,
            Protocol::Iterm => Protocol::Sixel,
            Protocol::Sixel => Protocol::HalfBlocks,
            Protocol::HalfBlocks => Protocol::Off,
            Protocol::Off => Protocol::Kitty,
        }
    }

    /// Parse a config value; `Ok(None)` means "auto".
    pub fn parse(setting: &str) -> Option<Option<Protocol>> {
        match setting.trim().to_lowercase().as_str() {
            "auto" | "" => Some(None),
            "kitty" => Some(Some(Protocol::Kitty)),
            "iterm" | "iterm2" => Some(Some(Protocol::Iterm)),
            "sixel" => Some(Some(Protocol::Sixel)),
            "halfblocks" | "half-blocks" | "blocks" => Some(Some(Protocol::HalfBlocks)),
            "none" | "off" => Some(Some(Protocol::Off)),
            _ => None,
        }
    }

    /// True for protocols that bypass the cell buffer.
    pub fn is_raster(self) -> bool {
        matches!(self, Protocol::Kitty | Protocol::Iterm | Protocol::Sixel)
    }
}

/// Guess the best protocol from the environment. Unknown terminals and tmux get half-blocks.
pub fn detect_with(get: &dyn Fn(&str) -> Option<String>) -> Protocol {
    let term = get("TERM").unwrap_or_default().to_lowercase();
    let program = get("TERM_PROGRAM").unwrap_or_default().to_lowercase();
    if get("TMUX").is_some() || term.starts_with("screen") || term.starts_with("tmux") {
        return Protocol::HalfBlocks; // passthrough is not attempted
    }
    if get("KITTY_WINDOW_ID").is_some()
        || term.contains("kitty")
        || term.contains("ghostty")
        || program == "ghostty"
    {
        return Protocol::Kitty;
    }
    if program == "wezterm" || program == "iterm.app" {
        return Protocol::Iterm;
    }
    if term.contains("foot")
        || term.contains("sixel")
        || term.starts_with("mlterm")
        || term == "contour"
    {
        return Protocol::Sixel;
    }
    Protocol::HalfBlocks
}

pub fn detect() -> Protocol {
    detect_with(&|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
}

/// Resolve the `image_protocol` config value.
pub fn resolve(setting: &str) -> Protocol {
    match Protocol::parse(setting) {
        Some(Some(p)) => p,
        _ => detect(),
    }
}

// ---- file types --------------------------------------------------------------------

pub fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
    )
}

/// Pixel size from the file header only; cheap enough to call while building a preview.
pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

// ---- requests and results ----------------------------------------------------------

/// Everything that determines the rendered output; equal requests give equal results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
    pub protocol: Protocol,
    pub cols: u16,
    pub rows: u16,
    pub cell_px: (u16, u16),
    /// Background used to flatten transparency.
    pub bg: (u8, u8, u8),
}

/// A half-block image: `cols` x `rows * 2` pixels, two pixels per terminal cell.
#[derive(Debug, Clone)]
pub struct CellImage {
    pub cols: u16,
    pub rows: u16,
    /// Row-major, `cols * rows * 2` entries.
    pub pixels: Vec<[u8; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeKind {
    Kitty,
    /// Pixels live in the cells (iTerm2, Sixel): the area must be cleared to remove them.
    Raster,
}

#[derive(Debug, Clone)]
pub struct EscapeImage {
    pub cols: u16,
    pub rows: u16,
    pub kind: EscapeKind,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub enum Rendered {
    Cells(CellImage),
    Escape(EscapeImage),
}

impl Rendered {
    /// Size in terminal cells.
    pub fn cell_size(&self) -> (u16, u16) {
        match self {
            Rendered::Cells(c) => (c.cols, c.rows),
            Rendered::Escape(e) => (e.cols, e.rows),
        }
    }
}

pub struct ImageMsg {
    pub request: Request,
    pub result: Result<Arc<Rendered>, String>,
}

pub fn spawn(request: Request, tx: Sender<ImageMsg>) {
    thread::spawn(move || {
        let result = render(&request).map(Arc::new);
        let _ = tx.send(ImageMsg { request, result });
    });
}

// ---- decoding ------------------------------------------------------------------------

pub fn decode(path: &Path) -> Result<DynamicImage, String> {
    use image::ImageDecoder;

    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMAGE_FILE_BYTES {
        return Err(format!(
            "Image is larger than {} MiB",
            MAX_IMAGE_FILE_BYTES / 1024 / 1024
        ));
    }
    let reader = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_ALLOC_BYTES);
    limits.max_image_width = Some(30_000);
    limits.max_image_height = Some(30_000);
    decoder.set_limits(limits).map_err(|e| e.to_string())?;
    // Phone photos store rotation in EXIF instead of rotating the pixels.
    let orientation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Some(orientation) = orientation {
        img.apply_orientation(orientation);
    }
    Ok(img)
}

/// Flatten transparency onto `bg`.
fn flatten(img: &DynamicImage, bg: (u8, u8, u8)) -> RgbImage {
    let rgba = img.to_rgba8();
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = u32::from(p[3]);
        let mix =
            |fg: u8, back: u8| ((u32::from(fg) * a + u32::from(back) * (255 - a)) / 255) as u8;
        out.put_pixel(
            x,
            y,
            image::Rgb([mix(p[0], bg.0), mix(p[1], bg.1), mix(p[2], bg.2)]),
        );
    }
    out
}

/// Scale `(w, h)` to fit `(box_w, box_h)`, keeping the aspect ratio. Never below 1px.
/// `allow_upscale` lets small images grow to fill the box.
pub fn fit(w: u32, h: u32, box_w: u32, box_h: u32, allow_upscale: bool) -> (u32, u32) {
    let mut scale =
        (f64::from(box_w) / f64::from(w.max(1))).min(f64::from(box_h) / f64::from(h.max(1)));
    if !allow_upscale {
        scale = scale.min(1.0);
    }
    (
        ((f64::from(w) * scale).round() as u32).max(1),
        ((f64::from(h) * scale).round() as u32).max(1),
    )
}

pub fn render(req: &Request) -> Result<Rendered, String> {
    let cols = u32::from(req.cols.max(1));
    let rows = u32::from(req.rows.max(1));
    let rgb = flatten(&decode(&req.path)?, req.bg);

    if req.protocol == Protocol::HalfBlocks {
        // One cell = 1 pixel wide, 2 pixels tall.
        let (tw, th) = fit(rgb.width(), rgb.height(), cols, rows * 2, true);
        let small = image::imageops::resize(&rgb, tw, th, FilterType::Triangle);
        let used_rows = th.div_ceil(2);
        let mut pixels = Vec::with_capacity((tw * used_rows * 2) as usize);
        for y in 0..used_rows * 2 {
            for x in 0..tw {
                pixels.push(if y < th {
                    small.get_pixel(x, y).0
                } else {
                    [req.bg.0, req.bg.1, req.bg.2]
                });
            }
        }
        return Ok(Rendered::Cells(CellImage {
            cols: tw as u16,
            rows: used_rows as u16,
            pixels,
        }));
    }

    let (cw, ch) = (
        u32::from(req.cell_px.0.max(1)),
        u32::from(req.cell_px.1.max(1)),
    );
    let box_w = (cols * cw).min(MAX_RASTER_PX);
    let box_h = (rows * ch).min(MAX_RASTER_PX);
    let (tw, th) = fit(rgb.width(), rgb.height(), box_w, box_h, false);
    let small = image::imageops::resize(&rgb, tw, th, FilterType::Triangle);
    let used_cols = tw.div_ceil(cw).min(cols).max(1) as u16;
    let used_rows = th.div_ceil(ch).min(rows).max(1) as u16;

    let (kind, data) = match req.protocol {
        Protocol::Sixel => (EscapeKind::Raster, encode::sixel(&small)),
        Protocol::Kitty | Protocol::Iterm => {
            let mut png = Vec::new();
            DynamicImage::ImageRgb8(small)
                .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            if req.protocol == Protocol::Kitty {
                (
                    EscapeKind::Kitty,
                    encode::kitty(&png, used_cols, used_rows, KITTY_IMAGE_ID),
                )
            } else {
                (
                    EscapeKind::Raster,
                    encode::iterm(&png, used_cols, used_rows),
                )
            }
        }
        Protocol::HalfBlocks | Protocol::Off => return Err("images are disabled".into()),
    };
    Ok(Rendered::Escape(EscapeImage {
        cols: used_cols,
        rows: used_rows,
        kind,
        data,
    }))
}

// ---- presenting escape-sequence images -------------------------------------------------

/// An escape-sequence image to place at `rect` once the frame is on screen.
#[derive(Debug, Clone)]
pub struct Overlay {
    pub rect: Rect,
    pub image: Arc<Rendered>,
}

impl Overlay {
    fn same_as(&self, other: &Overlay) -> bool {
        self.rect == other.rect && Arc::ptr_eq(&self.image, &other.image)
    }

    fn kind(&self) -> Option<EscapeKind> {
        match &*self.image {
            Rendered::Escape(e) => Some(e.kind),
            Rendered::Cells(_) => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct OverlayState {
    /// Set by the renderer each frame.
    pub wanted: Option<Overlay>,
    shown: Option<Overlay>,
    /// Forget what is on screen (resize, protocol switch).
    reset: bool,
}

impl OverlayState {
    pub fn invalidate(&mut self) {
        self.reset = true;
    }

    /// True if removing what is shown requires wiping and redrawing the cells.
    pub fn needs_clear(&self) -> bool {
        let changing = match (&self.shown, &self.wanted) {
            (Some(shown), Some(wanted)) => !shown.same_as(wanted),
            (Some(_), None) => true,
            _ => false,
        };
        let raster_shown = self.shown.as_ref().and_then(Overlay::kind) == Some(EscapeKind::Raster);
        (changing || self.reset) && raster_shown
    }

    /// Write the pending change to the terminal.
    pub fn present(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.needs_clear() {
            self.shown = None; // the caller wiped the screen
        }
        let unchanged = match (&self.shown, &self.wanted) {
            (Some(a), Some(b)) => a.same_as(b),
            (None, None) => true,
            _ => false,
        };
        if unchanged && !self.reset {
            return Ok(());
        }
        if self.shown.as_ref().and_then(Overlay::kind) == Some(EscapeKind::Kitty) || self.reset {
            out.write_all(encode::KITTY_DELETE_ALL)?;
        }
        self.reset = false;
        self.shown = None;
        if let Some(wanted) = &self.wanted {
            if let Rendered::Escape(esc) = &*wanted.image {
                let (x, y) = (wanted.rect.x + 1, wanted.rect.y + 1);
                out.write_all(format!("\x1b[{y};{x}H").as_bytes())?;
                out.write_all(&esc.data)?;
                self.shown = Some(wanted.clone());
            }
        }
        out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| (*v).to_string())
        }
    }

    #[test]
    fn detects_terminals() {
        assert_eq!(
            detect_with(&env(&[("KITTY_WINDOW_ID", "3"), ("TERM", "xterm-kitty")])),
            Protocol::Kitty
        );
        assert_eq!(
            detect_with(&env(&[("TERM", "xterm-ghostty")])),
            Protocol::Kitty
        );
        assert_eq!(
            detect_with(&env(&[("TERM_PROGRAM", "WezTerm")])),
            Protocol::Iterm
        );
        assert_eq!(detect_with(&env(&[("TERM", "foot")])), Protocol::Sixel);
        assert_eq!(
            detect_with(&env(&[("TERM", "alacritty")])),
            Protocol::HalfBlocks
        );
        assert_eq!(
            detect_with(&env(&[("TERM", "xterm-256color")])),
            Protocol::HalfBlocks
        );
        assert_eq!(
            detect_with(&env(&[("TERM", "xterm-kitty"), ("TMUX", "/tmp/x")])),
            Protocol::HalfBlocks
        );
    }

    #[test]
    fn config_values_parse() {
        assert_eq!(Protocol::parse("auto"), Some(None));
        assert_eq!(Protocol::parse("KITTY"), Some(Some(Protocol::Kitty)));
        assert_eq!(Protocol::parse("iterm2"), Some(Some(Protocol::Iterm)));
        assert_eq!(Protocol::parse("none"), Some(Some(Protocol::Off)));
        assert_eq!(Protocol::parse("bogus"), None);
    }

    #[test]
    fn protocol_cycle_visits_everything() {
        let mut p = Protocol::Kitty;
        let mut seen = vec![p];
        for _ in 0..4 {
            p = p.next();
            seen.push(p);
        }
        seen.dedup();
        assert_eq!(seen.len(), 5);
        assert_eq!(p.next(), Protocol::Kitty);
    }

    #[test]
    fn fitting_keeps_aspect_ratio() {
        assert_eq!(fit(1000, 500, 100, 100, false), (100, 50));
        assert_eq!(fit(500, 1000, 100, 100, false), (50, 100));
        assert_eq!(fit(10, 10, 100, 100, false), (10, 10), "no upscaling");
        assert_eq!(fit(10, 10, 100, 100, true), (100, 100));
        assert_eq!(fit(1, 1000, 10, 10, false), (1, 10));
    }

    #[test]
    fn recognises_image_extensions() {
        for name in ["a.png", "a.JPG", "a.jpeg", "a.webp", "a.gif", "a.bmp"] {
            assert!(is_image(Path::new(name)), "{name}");
        }
        assert!(!is_image(Path::new("a.txt")) && !is_image(Path::new("png")));
    }
}
