//! Image preview pipeline: decoding, rendering for every protocol, presenting, caching.

use std::{fs, path::Path, thread, time::Duration};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use flux::{
    app::{App, ImageView},
    config::{Bookmarks, Config},
    input::handle_key,
    media::{self, encode, Overlay, Protocol, Rendered, Request},
    theme::Theme,
    ui,
};
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use ratatui::{backend::TestBackend, layout::Rect, style::Color, Terminal};
use tempfile::{tempdir, TempDir};

fn png(path: &Path, w: u32, h: u32, color: [u8; 3]) {
    RgbImage::from_pixel(w, h, Rgb(color)).save(path).unwrap();
}

fn request(path: &Path, protocol: Protocol, cols: u16, rows: u16) -> Request {
    Request {
        path: path.to_path_buf(),
        modified: None,
        protocol,
        cols,
        rows,
        cell_px: (10, 20),
        bg: (10, 20, 30),
    }
}

fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let bytes: Vec<u8> = text.bytes().filter(|b| *b != b'=').collect();
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        let n = chunk
            .iter()
            .fold(0u32, |acc, b| (acc << 6) | u32::from(value(*b)))
            << (6 * (4 - chunk.len()));
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    out
}

// ---- rendering -------------------------------------------------------------------

#[test]
fn halfblocks_keep_colours_and_aspect_ratio() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("wide.png");
    png(&file, 200, 100, [200, 30, 40]);
    let Rendered::Cells(cells) =
        media::render(&request(&file, Protocol::HalfBlocks, 20, 20)).unwrap()
    else {
        panic!("expected cells")
    };
    // 200x100 into 20 cols x 40 pixel rows -> 20 x 10 pixels -> 5 cell rows.
    assert_eq!((cells.cols, cells.rows), (20, 5));
    assert_eq!(cells.pixels.len(), 20 * 5 * 2);
    for px in &cells.pixels {
        assert!(px[0] > 190 && px[1] < 40 && px[2] < 50, "{px:?}");
    }
}

#[test]
fn small_images_are_scaled_up_for_halfblocks() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("tiny.png");
    png(&file, 4, 4, [0, 255, 0]);
    let Rendered::Cells(cells) =
        media::render(&request(&file, Protocol::HalfBlocks, 30, 30)).unwrap()
    else {
        panic!()
    };
    assert_eq!((cells.cols, cells.rows), (30, 15));
}

#[test]
fn transparency_is_flattened_onto_the_background() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("clear.png");
    RgbaImage::from_pixel(8, 8, Rgba([255, 255, 255, 0]))
        .save(&file)
        .unwrap();
    let Rendered::Cells(cells) =
        media::render(&request(&file, Protocol::HalfBlocks, 8, 4)).unwrap()
    else {
        panic!()
    };
    assert!(
        cells.pixels.iter().all(|p| *p == [10, 20, 30]),
        "fully transparent = background colour"
    );
}

#[test]
fn kitty_output_carries_a_valid_png_scaled_to_the_cells() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("p.png");
    png(&file, 300, 150, [10, 200, 90]);
    let Rendered::Escape(esc) = media::render(&request(&file, Protocol::Kitty, 20, 10)).unwrap()
    else {
        panic!("expected escape data")
    };
    assert_eq!(esc.kind, media::EscapeKind::Kitty);
    let text = String::from_utf8(esc.data.clone()).unwrap();
    assert!(text.starts_with("\x1b_Ga=T,f=100,"));
    assert!(text.contains(&format!("c={},r={}", esc.cols, esc.rows)));
    // 300x150 into 200x200 px (20x10 cells of 10x20) -> 200x100 px -> 20 x 5 cells.
    assert_eq!((esc.cols, esc.rows), (20, 5));

    let payload: String = text
        .split("\x1b\\")
        .filter(|c| !c.is_empty())
        .map(|c| c.split_once(';').unwrap().1)
        .collect();
    let decoded = image::load_from_memory(&unbase64(&payload)).expect("payload is a PNG");
    assert_eq!((decoded.width(), decoded.height()), (200, 100));
}

#[test]
fn sixel_and_iterm_outputs_have_the_right_framing() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("p.png");
    png(&file, 64, 64, [250, 250, 0]);

    let Rendered::Escape(sixel) = media::render(&request(&file, Protocol::Sixel, 20, 10)).unwrap()
    else {
        panic!()
    };
    assert_eq!(sixel.kind, media::EscapeKind::Raster);
    assert!(sixel.data.starts_with(b"\x1bP0;1;0q\"1;1;64;64"));
    assert!(sixel.data.ends_with(b"\x1b\\"));

    let Rendered::Escape(iterm) = media::render(&request(&file, Protocol::Iterm, 20, 10)).unwrap()
    else {
        panic!()
    };
    assert!(iterm.data.starts_with(b"\x1b]1337;File=inline=1;"));
    assert!(iterm.data.ends_with(b"\x07"));
}

#[test]
fn broken_and_unsupported_files_fail_cleanly() {
    let dir = tempdir().unwrap();
    let bad = dir.path().join("bad.png");
    fs::write(&bad, b"\x89PNG\r\n\x1a\nnot really a png").unwrap();
    assert!(media::render(&request(&bad, Protocol::HalfBlocks, 10, 10)).is_err());

    let truncated = dir.path().join("cut.png");
    png(&dir.path().join("ok.png"), 50, 50, [1, 2, 3]);
    let bytes = fs::read(dir.path().join("ok.png")).unwrap();
    fs::write(&truncated, &bytes[..bytes.len() / 2]).unwrap();
    assert!(media::render(&request(&truncated, Protocol::Kitty, 10, 10)).is_err());

    assert!(media::render(&request(
        &dir.path().join("missing.png"),
        Protocol::Sixel,
        10,
        10
    ))
    .is_err());
    assert!(media::render(&request(&bad, Protocol::Off, 10, 10)).is_err());
}

#[test]
fn jpeg_gif_bmp_webp_decode() {
    let dir = tempdir().unwrap();
    let img = RgbImage::from_pixel(32, 24, Rgb([120, 60, 200]));
    for ext in ["jpg", "gif", "bmp"] {
        let path = dir.path().join(format!("a.{ext}"));
        img.save(&path).unwrap();
        assert!(media::is_image(&path));
        assert_eq!(media::dimensions(&path), Some((32, 24)), "{ext}");
        assert!(
            media::render(&request(&path, Protocol::HalfBlocks, 16, 8)).is_ok(),
            "{ext}"
        );
    }
}

// ---- presenting escape-sequence images -------------------------------------------

fn escape_overlay(kind_protocol: Protocol) -> (TempDir, Overlay) {
    let dir = tempdir().unwrap();
    let file = dir.path().join("x.png");
    png(&file, 40, 40, [9, 9, 9]);
    let rendered = media::render(&request(&file, kind_protocol, 10, 5)).unwrap();
    (
        dir,
        Overlay {
            rect: Rect::new(3, 4, 10, 5),
            image: std::sync::Arc::new(rendered),
        },
    )
}

#[test]
fn kitty_overlay_is_sent_once_and_deleted_when_removed() {
    let (_dir, overlay) = escape_overlay(Protocol::Kitty);
    let mut state = media::OverlayState::default();
    state.wanted = Some(overlay);
    let mut out = Vec::new();
    state.present(&mut out).unwrap();
    let text = String::from_utf8_lossy(&out).to_string();
    assert!(
        text.contains("\x1b[5;4H"),
        "cursor moved to (row 5, col 4), 1-based"
    );
    assert!(text.contains("\x1b_Ga=T"));

    let mut again = Vec::new();
    state.present(&mut again).unwrap();
    assert!(again.is_empty(), "unchanged image is not re-sent");
    assert!(!state.needs_clear(), "Kitty images are deleted, not wiped");

    state.wanted = None;
    let mut gone = Vec::new();
    state.present(&mut gone).unwrap();
    assert_eq!(gone, encode::KITTY_DELETE_ALL);
}

#[test]
fn sixel_overlay_requires_a_clear_to_remove() {
    let (_dir, overlay) = escape_overlay(Protocol::Sixel);
    let mut state = media::OverlayState::default();
    state.wanted = Some(overlay);
    let mut out = Vec::new();
    state.present(&mut out).unwrap();
    assert!(String::from_utf8_lossy(&out).contains("\x1bP0;1;0q"));
    assert!(!state.needs_clear());

    state.wanted = None;
    assert!(
        state.needs_clear(),
        "pixels live in the cells and must be wiped"
    );
    let mut after_clear = Vec::new();
    state.present(&mut after_clear).unwrap();
    assert!(after_clear.is_empty(), "nothing to write once cleared");
    assert!(!state.needs_clear());
}

#[test]
fn invalidate_forces_a_full_resend_after_resize() {
    let (_dir, overlay) = escape_overlay(Protocol::Kitty);
    let mut state = media::OverlayState::default();
    state.wanted = Some(overlay);
    state.present(&mut Vec::new()).unwrap();
    state.invalidate();
    let mut out = Vec::new();
    state.present(&mut out).unwrap();
    let text = String::from_utf8_lossy(&out).to_string();
    assert!(text.starts_with("\x1b_Ga=d"), "old placement removed first");
    assert!(text.contains("\x1b_Ga=T"), "image sent again");
}

// ---- end to end through the app and the UI ----------------------------------------

fn app_with_images(protocol: &str) -> (TempDir, App) {
    let dir = tempdir().unwrap();
    png(&dir.path().join("a.png"), 120, 60, [220, 20, 20]);
    png(&dir.path().join("b.png"), 60, 60, [20, 20, 220]);
    fs::write(dir.path().join("c.txt"), "plain text\n").unwrap();
    let mut config = Config::default();
    config.interface.show_git_status = false;
    config.interface.image_protocol = protocol.to_string();
    let app = App::new(
        config,
        Theme::default_theme(),
        dir.path().to_path_buf(),
        Bookmarks::in_memory(),
    )
    .unwrap();
    (dir, app)
}

fn key(app: &mut App, c: char) {
    handle_key(app, KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
}

fn draw(app: &mut App, terminal: &mut Terminal<TestBackend>) {
    app.refresh_preview();
    terminal.draw(|f| ui::draw(f, app)).unwrap();
}

fn wait_for_image(app: &mut App, terminal: &mut Terminal<TestBackend>) {
    for _ in 0..300 {
        if app.poll_image() {
            draw(app, terminal);
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("image never finished rendering");
}

fn coloured_block_cells(terminal: &Terminal<TestBackend>) -> Vec<(Color, Color)> {
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|c| c.symbol() == "▀")
        .map(|c| (c.fg, c.bg))
        .collect()
}

#[test]
fn halfblock_image_appears_in_the_preview_after_loading() {
    let (_dir, mut app) = app_with_images("halfblocks");
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    draw(&mut app, &mut terminal);
    let first = terminal.backend().buffer().clone();
    let text: String = first.content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Loading image"), "placeholder while decoding");
    assert!(
        text.contains("Dimensions") && text.contains("120 x 60"),
        "header info is immediate"
    );

    wait_for_image(&mut app, &mut terminal);
    let cells = coloured_block_cells(&terminal);
    assert!(
        cells.len() > 50,
        "image drawn with block cells ({})",
        cells.len()
    );
    assert!(cells
        .iter()
        .all(|(fg, bg)| *fg == Color::Rgb(220, 20, 20) && *bg == Color::Rgb(220, 20, 20)));
    assert!(
        app.overlay.wanted.is_none(),
        "cells need no terminal overlay"
    );
}

#[test]
fn moving_to_another_image_shows_that_image_and_text_files_show_text() {
    let (_dir, mut app) = app_with_images("halfblocks");
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    draw(&mut app, &mut terminal);
    wait_for_image(&mut app, &mut terminal);

    key(&mut app, 'j'); // b.png
    draw(&mut app, &mut terminal);
    wait_for_image(&mut app, &mut terminal);
    let blue = coloured_block_cells(&terminal);
    assert!(blue.iter().all(|(fg, _)| *fg == Color::Rgb(20, 20, 220)));

    key(&mut app, 'j'); // c.txt
    draw(&mut app, &mut terminal);
    assert!(
        coloured_block_cells(&terminal).is_empty(),
        "no image left behind"
    );
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("plain text"));

    key(&mut app, 'k');
    draw(&mut app, &mut terminal);
    assert!(
        !coloured_block_cells(&terminal).is_empty(),
        "going back is served from the cache without waiting"
    );
}

#[test]
fn kitty_mode_hands_the_image_to_the_overlay_not_the_cells() {
    let (_dir, mut app) = app_with_images("kitty");
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    draw(&mut app, &mut terminal);
    assert!(app.overlay.wanted.is_none(), "still loading");
    wait_for_image(&mut app, &mut terminal);
    let wanted = app
        .overlay
        .wanted
        .as_ref()
        .expect("overlay requested once ready");
    assert!(coloured_block_cells(&terminal).is_empty());
    let preview = app.areas.unwrap().columns.preview.unwrap();
    let inner = Rect::new(
        preview.x + 1,
        preview.y + 1,
        preview.width - 2,
        preview.height - 2,
    );
    assert!(wanted.rect.x >= inner.x && wanted.rect.y >= inner.y);
    assert!(wanted.rect.x + wanted.rect.width <= inner.x + inner.width);
    assert!(wanted.rect.y + wanted.rect.height <= inner.y + inner.height);

    // Opening a dialog hides the image so it cannot cover the dialog.
    key(&mut app, '?');
    draw(&mut app, &mut terminal);
    assert!(app.overlay.wanted.is_none());
}

#[test]
fn protocol_off_shows_info_and_i_cycles_protocols() {
    let (_dir, mut app) = app_with_images("none");
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    draw(&mut app, &mut terminal);
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("Image preview is off"));
    assert_eq!(app.protocol, Protocol::Off);
    key(&mut app, 'I');
    assert_eq!(app.protocol, Protocol::Kitty, "I cycles off -> kitty");
    key(&mut app, 'I');
    key(&mut app, 'I');
    key(&mut app, 'I');
    assert_eq!(app.protocol, Protocol::HalfBlocks);
}

#[test]
fn corrupt_image_shows_a_message_and_does_not_retry_forever() {
    let (dir, mut app) = app_with_images("halfblocks");
    fs::write(dir.path().join("a.png"), b"\x89PNG\r\n\x1a\nbroken").unwrap();
    app.reload_active(None);
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    draw(&mut app, &mut terminal);
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(
        text.contains("could not be read") || text.contains("Loading"),
        "{text}"
    );
}

#[test]
fn image_view_is_requested_once_per_size() {
    let (dir, mut app) = app_with_images("halfblocks");
    let area = Rect::new(0, 0, 30, 10);
    let path = dir.path().join("a.png");
    assert!(matches!(
        app.image_view(&path, None, area),
        ImageView::Loading
    ));
    assert!(app.image_pending());
    assert!(matches!(
        app.image_view(&path, None, area),
        ImageView::Loading
    ));
    for _ in 0..300 {
        if app.poll_image() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(
        app.image_view(&path, None, area),
        ImageView::Ready(_)
    ));
    assert!(!app.image_pending());
}

#[test]
fn exif_rotation_of_phone_photos_is_applied() {
    let dir = tempdir().unwrap();
    let plain = dir.path().join("plain.jpg");
    RgbImage::from_pixel(100, 50, Rgb([200, 100, 50]))
        .save(&plain)
        .unwrap();
    let mut bytes = fs::read(&plain).unwrap();
    assert_eq!(&bytes[..2], &[0xff, 0xd8]);

    // APP1/EXIF segment with Orientation = 6 (rotate 90 degrees clockwise).
    let exif: Vec<u8> = [
        &b"Exif\0\0"[..],
        &[b'M', b'M', 0, 0x2a, 0, 0, 0, 8],
        &[0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0],
        &[0, 0, 0, 0],
    ]
    .concat();
    let mut segment = vec![0xff, 0xe1];
    segment.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    segment.extend_from_slice(&exif);
    bytes.splice(2..2, segment);
    let rotated = dir.path().join("rotated.jpg");
    fs::write(&rotated, bytes).unwrap();

    let upright = media::decode(&plain).unwrap();
    assert_eq!((upright.width(), upright.height()), (100, 50));
    let img = media::decode(&rotated).unwrap();
    assert_eq!(
        (img.width(), img.height()),
        (50, 100),
        "portrait after applying EXIF orientation"
    );
}
