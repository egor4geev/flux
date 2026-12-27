//! Procedural lazy PNG generator for scenario shots: draws distinct mini-dashboards, charts,
//! Kanban columns, contrast matrices, and site wireframes in both light and dark themes.

use std::sync::Arc;

use image::{Rgba, RgbaImage};

use crate::api::gallery::{BoardSnapshotLoader, SnapshotBytes, SnapshotRequest};
use crate::services::gallery_fixtures::structs::fixture_snapshot_loader::FixtureSnapshotLoader;

impl BoardSnapshotLoader for FixtureSnapshotLoader {
    fn load(&self, request: &SnapshotRequest) -> Option<SnapshotBytes> {
        let hash = hash_str(&request.snapshot_key);
        let site = request.snapshot_key.contains("polka") || request.snapshot_key.contains("site");
        let dark = request.dark_theme && !site;
        let (w, h) = if request.snapshot_key.contains("phone") {
            (220, 420)
        } else {
            (480, 320)
        };
        let img = render_card_artwork(w, h, hash, dark, site);
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .ok()?;
        Some(SnapshotBytes {
            bytes: Arc::from(png),
            media_type: "image/png".to_string(),
        })
    }
}

fn hash_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn render_card_artwork(w: u32, h: u32, seed: u64, dark: bool, site: bool) -> RgbaImage {
    let bg = if dark {
        Rgba([28, 32, 39, 255])
    } else {
        Rgba([248, 250, 252, 255])
    };
    let panel = if dark {
        Rgba([38, 44, 54, 255])
    } else {
        Rgba([255, 255, 255, 255])
    };
    let line = if dark {
        Rgba([62, 70, 84, 255])
    } else {
        Rgba([226, 232, 240, 255])
    };
    let text = if dark {
        Rgba([210, 218, 230, 255])
    } else {
        Rgba([51, 65, 85, 255])
    };
    let accents = [
        Rgba([59, 130, 246, 255]),
        Rgba([16, 185, 129, 255]),
        Rgba([245, 158, 11, 255]),
        Rgba([139, 92, 246, 255]),
        Rgba([239, 68, 68, 255]),
    ];
    let accent = accents[(seed as usize) % accents.len()];
    let accent2 = accents[((seed as usize) + 2) % accents.len()];

    let mut img = RgbaImage::from_pixel(w, h, bg);
    // Header bar
    fill_rect(&mut img, 18, 16, w / 3, 12, text);
    fill_rect(&mut img, 18, 34, w / 2, 7, line);
    fill_rect(&mut img, w.saturating_sub(78), 16, 60, 18, accent);

    match (seed % 4, site) {
        (_, true) => draw_site(&mut img, panel, line, accent, accent2),
        (0, _) => draw_bars(&mut img, panel, line, accent, accent2, seed),
        (1, _) => draw_columns(&mut img, panel, line, accent, text),
        (2, _) => draw_matrix(&mut img, panel, line, accent, accent2),
        _ => draw_nodes(&mut img, panel, line, accent, accent2),
    }
    img
}

fn draw_bars(
    img: &mut RgbaImage,
    panel: Rgba<u8>,
    line: Rgba<u8>,
    accent: Rgba<u8>,
    warn: Rgba<u8>,
    seed: u64,
) {
    let (w, h) = img.dimensions();
    // 4 KPI tiles
    let kpi_w = (w.saturating_sub(54)) / 4;
    for i in 0..4 {
        let x = 18 + i * (kpi_w + 6);
        fill_rect(img, x, 56, kpi_w, 46, panel);
        stroke_rect(img, x, 56, kpi_w, 46, line);
        fill_rect(img, x + 8, 66, kpi_w / 2, 7, line);
        fill_rect(
            img,
            x + 8,
            80,
            (kpi_w * 2) / 3,
            11,
            if i == 0 { accent } else { warn },
        );
    }
    // Bar chart
    let chart_y = 116;
    let chart_h = h.saturating_sub(chart_y + 20);
    fill_rect(img, 18, chart_y, w - 36, chart_h, panel);
    stroke_rect(img, 18, chart_y, w - 36, chart_h, line);
    let bars = 14u32;
    let slot = (w - 60) / bars;
    for i in 0..bars {
        let pct = 28 + ((seed.wrapping_add(i as u64 * 17).wrapping_mul(31)) % 66) as u32;
        let bh = (chart_h.saturating_sub(30) * pct) / 100;
        let bx = 30 + i * slot;
        let by = chart_y + chart_h - 14 - bh;
        let col = if i == 9 { warn } else { accent };
        fill_rect(img, bx, by, slot.saturating_sub(6).max(4), bh, col);
    }
}

fn draw_columns(
    img: &mut RgbaImage,
    panel: Rgba<u8>,
    line: Rgba<u8>,
    accent: Rgba<u8>,
    text: Rgba<u8>,
) {
    let (w, h) = img.dimensions();
    let cols = 4u32;
    let cw = (w.saturating_sub(36 + (cols - 1) * 10)) / cols;
    for c in 0..cols {
        let x = 18 + c * (cw + 10);
        fill_rect(img, x, 58, cw, h.saturating_sub(76), panel);
        stroke_rect(img, x, 58, cw, h.saturating_sub(76), line);
        fill_rect(
            img,
            x + 10,
            70,
            cw.saturating_sub(24),
            9,
            if c == 0 { accent } else { text },
        );
        for row in 0..4 {
            let y = 92 + row * 40;
            if y + 26 < h - 18 {
                fill_rect(img, x + 10, y, cw.saturating_sub(20), 26, line);
            }
        }
    }
}

fn draw_matrix(
    img: &mut RgbaImage,
    panel: Rgba<u8>,
    line: Rgba<u8>,
    accent: Rgba<u8>,
    accent2: Rgba<u8>,
) {
    let (w, h) = img.dimensions();
    fill_rect(img, 18, 56, w - 36, h - 74, panel);
    stroke_rect(img, 18, 56, w - 36, h - 74, line);
    for r in 0..6u32 {
        let y = 72 + r * 34;
        if y + 20 > h - 22 {
            break;
        }
        fill_rect(img, 30, y, 74, 12, line);
        for c in 0..4u32 {
            let x = 122 + c * ((w - 150) / 4);
            let col = if (r + c) % 3 == 0 { accent } else { accent2 };
            fill_rect(img, x, y - 2, 46, 18, col);
        }
    }
}

fn draw_nodes(
    img: &mut RgbaImage,
    panel: Rgba<u8>,
    line: Rgba<u8>,
    accent: Rgba<u8>,
    accent2: Rgba<u8>,
) {
    let (w, h) = img.dimensions();
    fill_rect(img, 18, 56, w - 36, h - 74, panel);
    stroke_rect(img, 18, 56, w - 36, h - 74, line);
    let boxes = [
        (36, 120, 94, 54, accent),
        (170, 78, 110, 44, accent2),
        (170, 140, 110, 44, accent),
        (170, 202, 110, 44, accent2),
        (320, 108, 110, 52, accent),
        (320, 182, 110, 52, line),
    ];
    for &(x, y, bw, bh, col) in &boxes {
        if x + bw < w - 18 && y + bh < h - 18 {
            fill_rect(img, x, y, bw, bh, line);
            stroke_rect(img, x, y, bw, bh, col);
            fill_rect(img, x + 10, y + 12, bw / 2, 8, col);
        }
    }
}

fn draw_site(
    img: &mut RgbaImage,
    _panel: Rgba<u8>,
    line: Rgba<u8>,
    accent: Rgba<u8>,
    accent2: Rgba<u8>,
) {
    let (w, h) = img.dimensions();
    fill_rect(
        img,
        18,
        56,
        w - 36,
        (h / 3).max(60),
        Rgba([254, 243, 199, 255]),
    );
    fill_rect(img, 32, 74, (w * 2) / 5, 16, Rgba([30, 41, 59, 255]));
    fill_rect(img, 32, 98, (w * 3) / 5, 10, Rgba([100, 116, 139, 255]));
    fill_rect(img, 32, 120, 88, 22, accent);
    let y0 = 66 + (h / 3).max(60);
    let cols = if w < 280 { 2 } else { 4 };
    let cw = (w.saturating_sub(36 + (cols - 1) * 10)) / cols;
    for i in 0..cols {
        let x = 18 + i * (cw + 10);
        let col = if i % 2 == 0 { accent } else { accent2 };
        fill_rect(img, x, y0, cw, h.saturating_sub(y0 + 20).min(110), col);
        stroke_rect(img, x, y0, cw, h.saturating_sub(y0 + 20).min(110), line);
    }
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    for py in y..y.saturating_add(h).min(ih) {
        for px in x..x.saturating_add(w).min(iw) {
            img.put_pixel(px, py, color);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    if w == 0 || h == 0 {
        return;
    }
    fill_rect(img, x, y, w, 1, color);
    fill_rect(img, x, y + h - 1, w, 1, color);
    fill_rect(img, x, y, 1, h, color);
    fill_rect(img, x + w - 1, y, 1, h, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::gallery_fixtures::{DEMO_NOW_UNIX, demo_boards, stress_boards};

    #[test]
    fn fixtures_produce_16_demo_and_200_stress_boards_with_valid_png_snapshots() {
        assert_eq!(demo_boards(DEMO_NOW_UNIX).len(), 16);
        assert_eq!(stress_boards(DEMO_NOW_UNIX, 200).len(), 200);

        let loader = FixtureSnapshotLoader;
        for (key, dark) in [
            ("snap-version", false),
            ("snap-revenue-dec", true),
            ("snap-polka-phone", true),
        ] {
            let bytes = loader
                .load(&SnapshotRequest {
                    board_id: "id".into(),
                    snapshot_key: key.into(),
                    dark_theme: dark,
                })
                .expect("valid png bytes");
            assert_eq!(bytes.media_type, "image/png");
            let decoded = image::load_from_memory(&bytes.bytes).expect("decodable png");
            assert!(decoded.width() > 100 && decoded.height() > 100);
        }
    }
}
