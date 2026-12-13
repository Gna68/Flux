//! Terminal image encodings: base64, Kitty graphics, iTerm2 inline images, Sixel.
//! Everything here is a pure function from pixels to bytes, so it is unit-tested
//! without a terminal.

use image::RgbImage;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Kitty graphics protocol (kitty, WezTerm, Ghostty, ...): transmit a PNG and
/// display it scaled into `cols` x `rows` cells at the cursor, without moving the cursor.
pub fn kitty(png: &[u8], cols: u16, rows: u16, id: u32) -> Vec<u8> {
    let payload = base64(png);
    let chunks: Vec<&[u8]> = payload.as_bytes().chunks(4096).collect();
    let mut out = Vec::with_capacity(payload.len() + chunks.len() * 16 + 64);
    for (i, chunk) in chunks.iter().enumerate() {
        let more = u8::from(i + 1 < chunks.len());
        if i == 0 {
            out.extend_from_slice(
                format!("\x1b_Ga=T,f=100,i={id},c={cols},r={rows},C=1,q=2,m={more};").as_bytes(),
            );
        } else {
            out.extend_from_slice(format!("\x1b_Gm={more};").as_bytes());
        }
        out.extend_from_slice(chunk);
        out.extend_from_slice(b"\x1b\\");
    }
    out
}

/// Remove every Kitty image (and free its memory).
pub const KITTY_DELETE_ALL: &[u8] = b"\x1b_Ga=d,d=A,q=2\x1b\\";

/// iTerm2 inline image protocol (iTerm2, WezTerm, mintty, ...).
pub fn iterm(png: &[u8], cols: u16, rows: u16) -> Vec<u8> {
    format!(
        "\x1b]1337;File=inline=1;size={};width={cols};height={rows};preserveAspectRatio=1:{}\x07",
        png.len(),
        base64(png)
    )
    .into_bytes()
}

const LEVELS_R: usize = 6;
const LEVELS_G: usize = 7;
const LEVELS_B: usize = 6;
const PALETTE: usize = LEVELS_R * LEVELS_G * LEVELS_B;
const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

fn quantize(v: u8, levels: usize, threshold: f32) -> usize {
    let step = 255.0 / (levels - 1) as f32;
    let dithered = f32::from(v) + (threshold - 0.5) * step;
    (dithered / step).round().clamp(0.0, (levels - 1) as f32) as usize
}

/// Sixel (foot, xterm, mlterm, WezTerm, Windows Terminal, ...). Uses a fixed
/// 252-colour palette with 4x4 ordered dithering; opaque, no transparency.
pub fn sixel(img: &RgbImage) -> Vec<u8> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut indices = vec![0u8; w * h];
    let mut used = [false; PALETTE];
    for y in 0..h {
        for x in 0..w {
            let px = img.get_pixel(x as u32, y as u32).0;
            let t = (f32::from(BAYER4[y % 4][x % 4]) + 0.5) / 16.0;
            let idx = (quantize(px[0], LEVELS_R, t) * LEVELS_G + quantize(px[1], LEVELS_G, t))
                * LEVELS_B
                + quantize(px[2], LEVELS_B, t);
            indices[y * w + x] = idx as u8;
            used[idx] = true;
        }
    }

    let mut out = Vec::with_capacity(w * h / 2 + 1024);
    out.extend_from_slice(format!("\x1bP0;1;0q\"1;1;{w};{h}").as_bytes());
    for (idx, _) in used.iter().enumerate().filter(|(_, u)| **u) {
        let r = idx / (LEVELS_G * LEVELS_B);
        let g = (idx / LEVELS_B) % LEVELS_G;
        let b = idx % LEVELS_B;
        out.extend_from_slice(
            format!(
                "#{idx};2;{};{};{}",
                r * 100 / (LEVELS_R - 1),
                g * 100 / (LEVELS_G - 1),
                b * 100 / (LEVELS_B - 1)
            )
            .as_bytes(),
        );
    }

    for band in (0..h).step_by(6) {
        let mut columns: Vec<Option<Vec<u8>>> = vec![None; PALETTE];
        for dy in 0..6 {
            let y = band + dy;
            if y >= h {
                break;
            }
            for x in 0..w {
                let idx = indices[y * w + x] as usize;
                columns[idx].get_or_insert_with(|| vec![0u8; w])[x] |= 1 << dy;
            }
        }
        for (idx, bits) in columns.iter().enumerate() {
            let Some(bits) = bits else { continue };
            out.extend_from_slice(format!("#{idx}").as_bytes());
            let mut x = 0;
            while x < w {
                let value = bits[x];
                let mut run = 1;
                while x + run < w && bits[x + run] == value {
                    run += 1;
                }
                let ch = value + 63;
                if run >= 4 {
                    out.extend_from_slice(format!("!{run}").as_bytes());
                    out.push(ch);
                } else {
                    out.extend(std::iter::repeat_n(ch, run));
                }
                x += run;
            }
            out.push(b'$');
        }
        out.push(b'-');
    }
    out.extend_from_slice(b"\x1b\\");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn kitty_chunks_are_small_and_terminated() {
        let data = vec![7u8; 10_000];
        let out = String::from_utf8(kitty(&data, 10, 5, 42)).unwrap();
        assert!(out.starts_with("\x1b_Ga=T,f=100,i=42,c=10,r=5,C=1,q=2,m=1;"));
        let chunks: Vec<&str> = out.split("\x1b\\").filter(|c| !c.is_empty()).collect();
        assert!(chunks.len() > 1);
        for (i, chunk) in chunks.iter().enumerate() {
            let payload = chunk.split_once(';').unwrap().1;
            assert!(payload.len() <= 4096);
            let last = i == chunks.len() - 1;
            assert!(
                chunk.contains(if last { "m=0" } else { "m=1" }),
                "chunk {i}"
            );
        }
        let joined: String = chunks
            .iter()
            .map(|c| c.split_once(';').unwrap().1)
            .collect();
        assert_eq!(joined, base64(&data));
    }

    #[test]
    fn iterm_sequence_is_well_formed() {
        let out = String::from_utf8(iterm(b"PNGDATA", 12, 6)).unwrap();
        assert!(out.starts_with("\x1b]1337;File=inline=1;size=7;width=12;height=6;"));
        assert!(out.ends_with(&format!(":{}\x07", base64(b"PNGDATA"))));
    }

    /// Minimal decoder for single-band output, enough to check pixel colours.
    fn decode_first_band(data: &[u8]) -> Vec<Option<(u8, u8, u8)>> {
        let text = std::str::from_utf8(data).unwrap();
        let body = text
            .strip_prefix("\x1bP0;1;0q")
            .unwrap()
            .strip_suffix("\x1b\\")
            .unwrap();
        let (attrs, rest) = body.split_once('#').unwrap();
        let w: usize = attrs
            .trim_start_matches('"')
            .split(';')
            .nth(2)
            .unwrap()
            .parse()
            .unwrap();
        let rest = format!("#{rest}");
        let mut palette = std::collections::HashMap::new();
        let mut pixels = vec![None; w];
        let mut current = (0, 0, 0);
        let mut x = 0;
        let bytes = rest.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'#' => {
                    let end = i
                        + 1
                        + bytes[i + 1..]
                            .iter()
                            .position(|b| !(b.is_ascii_digit() || *b == b';'))
                            .unwrap_or(bytes.len() - i - 1);
                    let parts: Vec<u32> = rest[i + 1..end]
                        .split(';')
                        .map(|p| p.parse().unwrap())
                        .collect();
                    if parts.len() == 5 {
                        palette.insert(
                            parts[0],
                            (
                                (parts[2] * 255 / 100) as u8,
                                (parts[3] * 255 / 100) as u8,
                                (parts[4] * 255 / 100) as u8,
                            ),
                        );
                    } else {
                        current = palette[&parts[0]];
                        x = 0;
                    }
                    i = end;
                }
                b'!' => {
                    let end = i
                        + 1
                        + bytes[i + 1..]
                            .iter()
                            .position(|b| !b.is_ascii_digit())
                            .unwrap();
                    let n: usize = rest[i + 1..end].parse().unwrap();
                    let bits = bytes[end] - 63;
                    for _ in 0..n {
                        if bits & 1 != 0 {
                            pixels[x] = Some(current);
                        }
                        x += 1;
                    }
                    i = end + 1;
                }
                b'$' | b'-' => i += 1,
                ch => {
                    if (ch - 63) & 1 != 0 {
                        pixels[x] = Some(current);
                    }
                    x += 1;
                    i += 1;
                }
            }
        }
        pixels
    }

    #[test]
    fn sixel_round_trips_solid_colours() {
        let mut img = RgbImage::new(8, 1);
        for x in 0..8 {
            img.put_pixel(
                x,
                0,
                if x < 4 {
                    Rgb([255, 0, 0])
                } else {
                    Rgb([0, 0, 255])
                },
            );
        }
        let out = sixel(&img);
        assert!(out.starts_with(b"\x1bP0;1;0q\"1;1;8;1"));
        assert!(out.ends_with(b"\x1b\\"));
        let px = decode_first_band(&out);
        assert_eq!(px[0], Some((255, 0, 0)));
        assert_eq!(px[3], Some((255, 0, 0)));
        assert_eq!(px[4], Some((0, 0, 255)));
        assert_eq!(px[7], Some((0, 0, 255)));
    }

    #[test]
    fn sixel_handles_odd_sizes_and_gradients() {
        let mut img = RgbImage::new(37, 13);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgb([(x * 7) as u8, (y * 19) as u8, 128]);
        }
        let out = sixel(&img);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.matches('-').count(), 3, "13 rows = 3 bands");
        assert!(text.matches(";2;").count() <= PALETTE);
        assert!(text.is_ascii());
    }
}
