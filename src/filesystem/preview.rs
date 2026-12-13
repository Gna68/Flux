//! Safe, bounded previews. Files are never read beyond [`MAX_PREVIEW_BYTES`],
//! non-regular files (fifos, devices) are never opened, and control
//! characters are stripped so file contents cannot inject terminal escapes.

use std::{
    fs::{self, File},
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::syntax::{self, Lang, Token};
use crate::media;

pub const MAX_PREVIEW_BYTES: usize = 64 * 1024;
pub const MAX_PREVIEW_LINES: usize = 500;
pub const MAX_LINE_CHARS: usize = 400;
const MAX_DIR_SCAN: usize = 2000;
const BINARY_SNIFF: usize = 8192;

#[derive(Debug, Clone)]
pub struct Meta {
    pub kind: &'static str,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: Option<u32>,
    pub link_target: Option<PathBuf>,
    /// Detected syntax-highlighting language, if any.
    pub syntax: Option<&'static str>,
    /// Pixel size for images (from the file header).
    pub dimensions: Option<(u32, u32)>,
}

#[derive(Debug, Clone)]
pub enum Body {
    Text {
        lines: Vec<String>,
        /// Highlight tokens, one list per line (empty lists for plain text).
        tokens: Vec<Vec<Token>>,
        truncated: bool,
    },
    Binary,
    /// A decodable image; the UI renders it asynchronously.
    Image {
        width: u32,
        height: u32,
    },
    Dir {
        /// `(name, is_dir)`, directories first.
        names: Vec<(String, bool)>,
        total: usize,
        /// True when the directory has more entries than were scanned.
        capped: bool,
    },
    Message(String),
}

#[derive(Debug, Clone)]
pub struct Preview {
    pub meta: Option<Meta>,
    pub body: Body,
}

pub fn build(path: &Path) -> Preview {
    let link_meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => return failed(e),
    };
    let link_target = link_meta
        .file_type()
        .is_symlink()
        .then(|| fs::read_link(path).ok())
        .flatten();
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if link_target.is_some() => {
            return Preview {
                meta: Some(Meta {
                    kind: "Broken symlink",
                    size: 0,
                    modified: None,
                    mode: None,
                    link_target,
                    syntax: None,
                    dimensions: None,
                }),
                body: Body::Message(format!("Link target is not accessible: {e}")),
            }
        }
        Err(e) => return failed(e),
    };

    let kind = if meta.is_dir() {
        "Directory"
    } else if meta.is_file() {
        "File"
    } else {
        "Special file"
    };
    let mut info = Meta {
        kind,
        size: meta.len(),
        modified: meta.modified().ok(),
        mode: Some(meta.permissions().mode() & 0o7777),
        link_target,
        syntax: None,
        dimensions: None,
    };

    let body = if meta.is_dir() {
        dir_body(path)
    } else if meta.is_file() && media::is_image(path) {
        match media::dimensions(path) {
            Some((width, height)) => {
                info.dimensions = Some((width, height));
                Body::Image { width, height }
            }
            None => Body::Message("Image could not be read (unsupported or corrupt)".into()),
        }
    } else if meta.is_file() {
        let lang = syntax::lang_for(path);
        let body = file_body(path, meta.len(), lang);
        if matches!(body, Body::Text { .. }) && lang != Lang::Plain {
            info.syntax = Some(lang.name());
        }
        body
    } else {
        Body::Message("Special file (device, socket or fifo): not opened".into())
    };
    Preview {
        meta: Some(info),
        body,
    }
}

fn failed(err: std::io::Error) -> Preview {
    let text = match err.kind() {
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => err.to_string(),
    };
    Preview {
        meta: None,
        body: Body::Message(text),
    }
}

fn dir_body(path: &Path) -> Body {
    let read = match fs::read_dir(path) {
        Ok(r) => r,
        Err(e) => {
            return Body::Message(match e.kind() {
                std::io::ErrorKind::PermissionDenied => "Permission denied".into(),
                _ => e.to_string(),
            })
        }
    };
    let mut names = Vec::new();
    let mut capped = false;
    for entry in read.flatten() {
        if names.len() >= MAX_DIR_SCAN {
            capped = true;
            break;
        }
        let is_dir = fs::metadata(entry.path()).is_ok_and(|m| m.is_dir());
        names.push((entry.file_name().to_string_lossy().into_owned(), is_dir));
    }
    names.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    let total = names.len();
    Body::Dir {
        names,
        total,
        capped,
    }
}

fn file_body(path: &Path, size: u64, lang: Lang) -> Body {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            return Body::Message(match e.kind() {
                std::io::ErrorKind::PermissionDenied => "Permission denied".into(),
                _ => e.to_string(),
            })
        }
    };
    let mut buf = Vec::new();
    if let Err(e) = file
        .take(MAX_PREVIEW_BYTES as u64 + 1)
        .read_to_end(&mut buf)
    {
        return Body::Message(format!("Read error: {e}"));
    }
    let mut truncated = buf.len() > MAX_PREVIEW_BYTES || size > MAX_PREVIEW_BYTES as u64;
    buf.truncate(MAX_PREVIEW_BYTES);
    if buf.is_empty() {
        return Body::Message("Empty file".into());
    }
    if buf[..buf.len().min(BINARY_SNIFF)].contains(&0) {
        return Body::Binary;
    }
    let text = match std::str::from_utf8(&buf) {
        Ok(t) => t,
        // A multi-byte character cut by the size limit is fine; anything else is not text.
        Err(e) if e.error_len().is_none() && truncated => {
            std::str::from_utf8(&buf[..e.valid_up_to()]).unwrap_or("")
        }
        Err(_) => return Body::Binary,
    };
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if lines.len() >= MAX_PREVIEW_LINES {
            truncated = true;
            break;
        }
        lines.push(sanitize_line(line));
    }
    let tokens = syntax::highlight(lang, &lines);
    Body::Text {
        lines,
        tokens,
        truncated,
    }
}

/// Expand tabs, drop control characters and cap the length of one line.
pub fn sanitize_line(line: &str) -> String {
    let mut out = String::new();
    for (count, c) in line.chars().enumerate() {
        if count >= MAX_LINE_CHARS {
            out.push('…');
            break;
        }
        match c {
            '\t' => out.push_str("    "),
            c if c.is_control() => out.push('·'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_escapes_and_tabs() {
        assert_eq!(sanitize_line("a\tb"), "a    b");
        assert_eq!(sanitize_line("\x1b[31mred"), "·[31mred");
    }
}
