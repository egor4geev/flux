//! A video's storyboard: evenly spaced frames from the system's decoder, laid out in a grid
//! with timestamp badges, one JPEG.

use std::path::Path;

use image::imageops::FilterType;
use image::{Rgb, RgbImage};

use crate::MediaError;
use crate::api::Storyboard;
use crate::services::extract::image::encode_jpeg;
#[cfg(target_os = "macos")]
use crate::services::extract::macos as backend;
use crate::services::extract::storyboard::{RawFrame, StoryboardOptions};
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use crate::services::extract::unsupported as backend;
#[cfg(target_os = "windows")]
use crate::services::extract::windows as backend;

/// Extracts frames from a video and composites them into a single JPEG storyboard grid with
/// timestamp badges (`0:00`, `0:03`, …) in the bottom-left corner of each tile.
pub fn video_storyboard(path: &Path, options: StoryboardOptions) -> Result<Storyboard, MediaError> {
    if !path.is_file() {
        return Err(MediaError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} not found", path.display()),
        )));
    }
    let opts = options.sanitized();
    let (duration_ms, frames) =
        backend::extract_video_frames(path, opts.max_frames, opts.interval_secs, opts.tile_size)?;
    if frames.is_empty() {
        return Err(MediaError::Format(
            "the video produced no decodable frames".into(),
        ));
    }
    compose_storyboard(&frames, duration_ms, opts.tile_size, opts.jpeg_quality)
}

/// Computes target frame timestamps (in ms) for a video of length `duration_ms`.
///
/// Short videos sample roughly every `interval_secs`; longer videos spread `max_frames` evenly
/// across `[0, last]`, leaving a small margin before EOF so the final frame isn't black/empty.
pub fn sample_timestamps_ms(duration_ms: u32, interval_secs: f32, max_frames: u32) -> Vec<u32> {
    let max_frames = max_frames.clamp(1, 16);
    if max_frames == 1 || duration_ms <= 500 {
        return vec![0];
    }
    let interval_ms = (interval_secs.clamp(0.5, 60.0) * 1000.0).round() as u32;
    let last_ms = duration_ms
        .saturating_sub(200)
        .max(duration_ms.saturating_mul(9) / 10);

    // Count how many frames fit at the requested interval; cap at `max_frames`.
    let natural_count = (duration_ms / interval_ms) + 1;
    let count = natural_count.min(max_frames).max(2);

    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let ts = if count == 1 {
            0
        } else {
            ((u64::from(last_ms) * u64::from(idx)) / u64::from(count - 1)) as u32
        };
        if out.last().copied() != Some(ts) {
            out.push(ts);
        }
    }
    out
}

/// Computes `(cols, rows)` for laying out `count` storyboard tiles cleanly.
pub fn storyboard_grid(count: usize) -> (u32, u32) {
    match count {
        0 | 1 => (1, 1),
        2 => (2, 1),
        3 => (3, 1),
        4 => (2, 2),
        5..=6 => (3, 2),
        7..=9 => (3, 3),
        10..=12 => (4, 3),
        _ => (4, 4),
    }
}

/// Composites `frames` into a JPEG grid with timestamp badges.
pub(crate) fn compose_storyboard(
    frames: &[RawFrame],
    duration_ms: u32,
    tile_size: u32,
    jpeg_quality: u8,
) -> Result<Storyboard, MediaError> {
    let tile = tile_size.clamp(128, 512);
    let gutter: u32 = 4;
    let (cols, rows) = storyboard_grid(frames.len());
    let canvas_w = cols * tile + (cols + 1) * gutter;
    let canvas_h = rows * tile + (rows + 1) * gutter;

    let bg = Rgb([20u8, 22u8, 26u8]);
    let mut canvas = RgbImage::from_pixel(canvas_w, canvas_h, bg);
    let mut timestamps_ms = Vec::with_capacity(frames.len());

    for (idx, frame) in frames.iter().take((cols * rows) as usize).enumerate() {
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let cell_x = gutter + col * (tile + gutter);
        let cell_y = gutter + row * (tile + gutter);

        // Scale the frame to fit inside `tile × tile` while preserving aspect ratio.
        let (fw, fh) = (frame.image.width().max(1), frame.image.height().max(1));
        let (dst_w, dst_h) = fit_dimensions(fw, fh, tile, tile);
        let scaled = if dst_w == fw && dst_h == fh {
            frame.image.clone()
        } else {
            image::imageops::resize(&frame.image, dst_w, dst_h, FilterType::Triangle)
        };
        let off_x = cell_x + (tile - dst_w) / 2;
        let off_y = cell_y + (tile - dst_h) / 2;
        image::imageops::overlay(&mut canvas, &scaled, i64::from(off_x), i64::from(off_y));

        // Draw crisp timestamp pill (`0:00`, `1:05`) in the bottom-left corner of the tile.
        let label = format_timestamp(frame.timestamp_ms);
        draw_timestamp_badge(&mut canvas, cell_x + 6, cell_y + tile - 24, &label);
        timestamps_ms.push(frame.timestamp_ms);
    }

    let jpeg = encode_jpeg(&canvas, jpeg_quality)?;
    Ok(Storyboard {
        jpeg,
        width: canvas_w,
        height: canvas_h,
        frame_count: timestamps_ms.len() as u32,
        duration_ms,
        timestamps_ms,
    })
}

fn fit_dimensions(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    let scale = (max_w as f32 / src_w as f32).min(max_h as f32 / src_h as f32);
    let w = ((src_w as f32 * scale).round() as u32).clamp(1, max_w);
    let h = ((src_h as f32 * scale).round() as u32).clamp(1, max_h);
    (w, h)
}

fn format_timestamp(ms: u32) -> String {
    let total_secs = (ms + 500) / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

/// 5×7 bitmap glyphs for digits `0`–`9` and `:` (rendered at 2× scale = 10×14 px).
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        _ => [0; 7],
    }
}

/// Draws a translucent dark pill with crisp white timestamp digits onto `canvas`.
fn draw_timestamp_badge(canvas: &mut RgbImage, x0: u32, y0: u32, text: &str) {
    let scale: u32 = 2;
    let char_w = 5 * scale;
    let char_h = 7 * scale;
    let spacing = 2;
    let pad_x = 5;
    let pad_y = 3;
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let text_w = chars.len() as u32 * char_w + (chars.len().saturating_sub(1) as u32) * spacing;
    let pill_w = text_w + pad_x * 2;
    let pill_h = char_h + pad_y * 2;

    let max_x = (x0 + pill_w).min(canvas.width());
    let max_y = (y0 + pill_h).min(canvas.height());

    // Blend a dark semi-opaque rectangle (alpha ≈ 0.72) with 1px rounded corners.
    for y in y0..max_y {
        for x in x0..max_x {
            let corner = (x == x0 || x + 1 == max_x) && (y == y0 || y + 1 == max_y);
            if corner {
                continue;
            }
            let px = canvas.get_pixel_mut(x, y);
            px[0] = ((u16::from(px[0]) * 72) / 256) as u8;
            px[1] = ((u16::from(px[1]) * 72) / 256) as u8;
            px[2] = ((u16::from(px[2]) * 72) / 256) as u8;
        }
    }

    let mut cx = x0 + pad_x;
    let cy = y0 + pad_y;
    for ch in chars {
        let rows = glyph_5x7(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits & (1 << (4 - rx))) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + rx * scale + sx;
                            let py = cy + ry as u32 * scale + sy;
                            if px < canvas.width() && py < canvas.height() {
                                canvas.put_pixel(px, py, Rgb([250, 250, 252]));
                            }
                        }
                    }
                }
            }
        }
        cx += char_w + spacing;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_timestamps_adapt_to_duration() {
        assert_eq!(sample_timestamps_ms(300, 2.5, 9), vec![0]);
        assert_eq!(sample_timestamps_ms(5_000, 2.5, 9), vec![0, 2_400, 4_800]);
        let long = sample_timestamps_ms(60_000, 2.5, 9);
        assert_eq!(long.len(), 9);
        assert_eq!(long[0], 0);
        assert!(long[8] >= 54_000 && long[8] < 60_000);
        assert!(long.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn storyboard_grid_layouts() {
        assert_eq!(storyboard_grid(1), (1, 1));
        assert_eq!(storyboard_grid(2), (2, 1));
        assert_eq!(storyboard_grid(3), (3, 1));
        assert_eq!(storyboard_grid(4), (2, 2));
        assert_eq!(storyboard_grid(6), (3, 2));
        assert_eq!(storyboard_grid(9), (3, 3));
        assert_eq!(storyboard_grid(12), (4, 3));
        assert_eq!(storyboard_grid(16), (4, 4));
    }

    #[test]
    fn composes_storyboard_with_timestamps_and_decodes_back() {
        let frames: Vec<RawFrame> = (0..4)
            .map(|i| {
                let color = Rgb([(i * 60) as u8, (200 - i * 40) as u8, (80 + i * 35) as u8]);
                RawFrame {
                    timestamp_ms: i * 3000,
                    image: RgbImage::from_pixel(240, 240, color),
                }
            })
            .collect();
        let board = compose_storyboard(&frames, 12_000, 160, 82).expect("compose");
        assert_eq!(board.frame_count, 4);
        assert_eq!(board.timestamps_ms, vec![0, 3000, 6000, 9000]);
        assert_eq!(board.width, 2 * 160 + 3 * 4);
        assert_eq!(board.height, 2 * 160 + 3 * 4);
        let decoded = image::load_from_memory(&board.jpeg).expect("valid jpeg");
        assert_eq!(decoded.width(), board.width);
        assert_eq!(decoded.height(), board.height);
    }
}
