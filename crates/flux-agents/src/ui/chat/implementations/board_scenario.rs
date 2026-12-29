//! Scenario-only actions and synthetic PNG board fixtures for headless verification of parts 1.3 & 1.6.

use std::io::Cursor;
use std::sync::Arc;

use flux_board::{Document, Placement};
use gpui::{Context, Div, InteractiveElement, actions};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::json;

use crate::ui::chat::AgentChat;
use flux_base::theme::{Appearance, Theme};

actions!(
    flux_board_scenario,
    [
        /// Loads scenarios 1, 2, 4, 7 with rich PNG snapshots (multi-board deck, side/full open).
        LoadDemo,
        /// Resets deck and opens the empty board ("Agent hasn't shown anything yet").
        LoadEmpty,
        /// Updates an inactive/hidden board to trigger the blue news dot and strip hint.
        SimulateNews,
        /// Raises a board question synced into the progress strip.
        SimulateQuestion,
        /// Toggles workspace occlusion so snapshot fallback can be verified.
        ToggleOccluded,
        /// Collapses the board to the floating corner thumbnail.
        ToThumbnail,
        /// Opens the board options/placement menu.
        OpenMenu,
    ]
);

pub(in crate::ui::chat) fn board_scenario_actions(
    element: Div,
    cx: &mut Context<AgentChat>,
) -> Div {
    element
        .on_action(cx.listener(|chat, _: &LoadDemo, _, cx| chat.scenario_load_demo(cx)))
        .on_action(cx.listener(|chat, _: &LoadEmpty, _, cx| chat.scenario_load_empty(cx)))
        .on_action(cx.listener(|chat, _: &SimulateNews, _, cx| chat.scenario_simulate_news(cx)))
        .on_action(
            cx.listener(|chat, _: &SimulateQuestion, _, cx| chat.scenario_simulate_question(cx)),
        )
        .on_action(cx.listener(|chat, _: &ToggleOccluded, _, cx| chat.scenario_toggle_occluded(cx)))
        .on_action(cx.listener(|chat, _: &ToThumbnail, _, cx| {
            chat.session.update(cx, |s, cx| {
                s.tuck_board(cx);
            });
            cx.notify();
        }))
        .on_action(cx.listener(|chat, _: &OpenMenu, _, cx| {
            chat.board.open_menu(None);
            cx.notify();
        }))
}

impl AgentChat {
    fn scenario_load_demo(&mut self, cx: &mut Context<Self>) {
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let wide = self.board_is_wide();
        self.session.update(cx, |s, cx| s.reset_board_deck(cx));

        let specs = [
            (
                "release",
                "Ход выпуска",
                "<h1>Flux 0.11.0-beta.2</h1>",
                render_release_png(dark),
                true,
            ),
            (
                "plan",
                "План 0.11.0",
                "<h1>Plan 0.11.0</h1>",
                render_plan_png(dark),
                false,
            ),
            (
                "site",
                "Страница",
                "<h1>Polka landing</h1>",
                render_site_png(dark),
                false,
            ),
            (
                "perf",
                "Разбор запроса",
                "<h1>Latency profile</h1>",
                render_perf_png(dark),
                false,
            ),
        ];
        for (id, title, html, png, attention) in specs {
            if let Ok(doc) = Document::new(html.into(), json!({"scenario": id}))
                && let Ok(rev) = self.session.update(cx, |s, cx| {
                    s.show_board(id.into(), title.into(), doc, attention, wide, cx)
                })
            {
                self.session.update(cx, |s, cx| {
                    s.set_board_snapshot(id, rev, png, cx);
                    s.set_board_ready(id, rev, true, cx);
                });
            }
        }
        // Keep first board selected while marking "plan" as having unread news for multi-tab testing.
        self.session.update(cx, |s, cx| {
            s.select_board("release", cx);
            if let Ok(rev) = s.update_board("plan", json!({"updated": true}), cx) {
                s.set_board_snapshot("plan", rev, render_plan_png(dark), cx);
            }
        });
        cx.notify();
    }

    fn scenario_load_empty(&mut self, cx: &mut Context<Self>) {
        let wide = self.board_is_wide();
        self.session.update(cx, |s, cx| {
            s.reset_board_deck(cx);
            let open = if wide {
                Placement::Side
            } else {
                Placement::Full
            };
            s.set_board_placement(open, cx);
        });
        cx.notify();
    }

    fn scenario_simulate_news(&mut self, cx: &mut Context<Self>) {
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let id = self
            .session
            .read(cx)
            .board_deck()
            .current()
            .map(|b| b.id().to_string());
        let Some(id) = id else {
            return;
        };
        if let Ok(rev) = self.session.update(cx, |s, cx| {
            s.update_board(&id, json!({"tick": 2, "news": true}), cx)
        }) {
            let png = match id.as_str() {
                "plan" => render_plan_png(dark),
                "site" => render_site_png(dark),
                "perf" => render_perf_png(dark),
                _ => render_release_png(dark),
            };
            self.session
                .update(cx, |s, cx| s.set_board_snapshot(&id, rev, png, cx));
        }
        cx.notify();
    }

    fn scenario_simulate_question(&mut self, cx: &mut Context<Self>) {
        let _ = self.ask_on_board(
            "engine-choice".into(),
            "Чем показывать страницы?".into(),
            vec!["Движок системы".into(), "Свой движок".into()],
            Some("plan".into()),
            cx,
        );
        cx.notify();
    }

    fn scenario_toggle_occluded(&mut self, cx: &mut Context<Self>) {
        let next = !self.board.is_occluded();
        self.set_board_occluded(next, cx);
    }
}

fn palette(dark: bool) -> [Rgba<u8>; 6] {
    if dark {
        [
            Rgba([24, 27, 34, 255]),   // bg
            Rgba([34, 38, 47, 255]),   // card
            Rgba([54, 60, 74, 255]),   // border
            Rgba([79, 146, 255, 255]), // accent
            Rgba([74, 200, 130, 255]), // ok
            Rgba([242, 168, 62, 255]), // warn
        ]
    } else {
        [
            Rgba([245, 247, 250, 255]), // bg
            Rgba([255, 255, 255, 255]), // card
            Rgba([224, 229, 236, 255]), // border
            Rgba([45, 114, 240, 255]),  // accent
            Rgba([42, 168, 102, 255]),  // ok
            Rgba([218, 132, 34, 255]),  // warn
        ]
    }
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    let (iw, ih) = img.dimensions();
    let x1 = (x + w).min(iw);
    let y1 = (y + h).min(ih);
    for py in y.min(ih)..y1 {
        for px in x.min(iw)..x1 {
            img.put_pixel(px, py, color);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    fill_rect(img, x, y, w, 2, color);
    fill_rect(img, x, y + h.saturating_sub(2), w, 2, color);
    fill_rect(img, x, y, 2, h, color);
    fill_rect(img, x + w.saturating_sub(2), y, 2, h, color);
}

fn encode_png(img: RgbaImage) -> Arc<[u8]> {
    let mut buf = Cursor::new(Vec::new());
    let _ = DynamicImage::ImageRgba8(img).write_to(&mut buf, ImageFormat::Png);
    Arc::from(buf.into_inner())
}

/// Scenario 1 «Ход выпуска»: progress bars, timeline, checks & limits cards.
fn render_release_png(dark: bool) -> Arc<[u8]> {
    let [bg, card, border, accent, ok, warn] = palette(dark);
    let mut img = RgbaImage::from_pixel(960, 680, bg);
    // Header title bars
    fill_rect(&mut img, 28, 24, 240, 20, accent);
    fill_rect(&mut img, 28, 52, 180, 10, border);
    fill_rect(&mut img, 810, 24, 120, 26, accent);
    // Question card
    fill_rect(&mut img, 28, 86, 904, 130, card);
    stroke_rect(&mut img, 28, 86, 904, 130, border);
    fill_rect(&mut img, 48, 106, 320, 14, accent);
    fill_rect(&mut img, 48, 136, 410, 62, bg);
    stroke_rect(&mut img, 48, 136, 410, 62, accent);
    fill_rect(&mut img, 476, 136, 436, 62, bg);
    stroke_rect(&mut img, 476, 136, 436, 62, border);
    // Gantt schedule card
    fill_rect(&mut img, 28, 234, 904, 240, card);
    stroke_rect(&mut img, 28, 234, 904, 240, border);
    let bars = [
        (220, 130, ok),
        (220, 190, ok),
        (250, 110, ok),
        (360, 210, accent),
        (330, 260, accent),
        (600, 140, border),
    ];
    for (i, (bx, bw, col)) in bars.iter().enumerate() {
        let y = 260 + (i as u32) * 32;
        fill_rect(&mut img, 48, y + 4, 140, 12, border);
        fill_rect(&mut img, *bx, y, *bw, 20, *col);
    }
    // Vertical now line
    fill_rect(&mut img, 540, 246, 2, 216, accent);
    // Bottom two summary cards (Checks + Limits)
    fill_rect(&mut img, 28, 492, 442, 160, card);
    stroke_rect(&mut img, 28, 492, 442, 160, border);
    fill_rect(&mut img, 490, 492, 442, 160, card);
    stroke_rect(&mut img, 490, 492, 442, 160, border);
    for i in 0..3u32 {
        let y = 532 + i * 36;
        fill_rect(&mut img, 48, y, 16, 16, ok);
        fill_rect(&mut img, 76, y + 2, 210, 12, border);
        fill_rect(&mut img, 514, y + 2, 90, 12, border);
        fill_rect(&mut img, 620, y + 4, 240, 10, bg);
        fill_rect(
            &mut img,
            620,
            y + 4,
            150 - i * 30,
            10,
            if i == 0 { warn } else { accent },
        );
    }
    encode_png(img)
}

/// Scenario 7 «План 0.11.0»: two decision cards + 4 beta swimlanes.
fn render_plan_png(dark: bool) -> Arc<[u8]> {
    let [bg, card, border, accent, ok, warn] = palette(dark);
    let mut img = RgbaImage::from_pixel(960, 680, bg);
    fill_rect(&mut img, 28, 24, 220, 22, accent);
    // Two decision cards
    for i in 0..2u32 {
        let y = 68 + i * 116;
        fill_rect(&mut img, 28, y, 904, 100, card);
        stroke_rect(&mut img, 28, y, 904, 100, border);
        fill_rect(&mut img, 48, y + 16, 280, 14, accent);
        fill_rect(&mut img, 48, y + 44, 412, 42, bg);
        stroke_rect(&mut img, 48, y + 44, 412, 42, accent);
        fill_rect(&mut img, 476, y + 44, 436, 42, bg);
        stroke_rect(&mut img, 476, y + 44, 436, 42, border);
    }
    // 4 betas grid
    let colors = [warn, ok, accent, border];
    for (i, col) in colors.iter().enumerate() {
        let y = 316 + (i as u32) * 86;
        fill_rect(&mut img, 28, y, 904, 72, card);
        stroke_rect(&mut img, 28, y, 904, 72, border);
        fill_rect(&mut img, 48, y + 16, 180, 14, *col);
        for j in 0..4u32 {
            fill_rect(&mut img, 48 + j * 212, y + 40, 196, 18, bg);
        }
    }
    encode_png(img)
}

/// Scenario 2 «Страница»: web page hero and feature cards.
fn render_site_png(dark: bool) -> Arc<[u8]> {
    let [bg, card, border, accent, ok, _] = palette(dark);
    let mut img = RgbaImage::from_pixel(960, 680, bg);
    fill_rect(&mut img, 48, 32, 864, 616, card);
    stroke_rect(&mut img, 48, 32, 864, 616, border);
    // Nav bar
    fill_rect(&mut img, 84, 58, 110, 18, accent);
    fill_rect(&mut img, 680, 58, 80, 14, border);
    fill_rect(&mut img, 780, 54, 96, 24, accent);
    // Hero banner
    fill_rect(&mut img, 84, 116, 792, 220, bg);
    fill_rect(&mut img, 120, 154, 380, 26, accent);
    fill_rect(&mut img, 120, 196, 460, 14, border);
    fill_rect(&mut img, 120, 242, 160, 38, ok);
    // Three cards
    for i in 0..3u32 {
        let x = 84 + i * 270;
        fill_rect(&mut img, x, 366, 252, 246, bg);
        stroke_rect(&mut img, x, 366, 252, 246, border);
        fill_rect(&mut img, x + 20, 388, 120, 16, accent);
        fill_rect(&mut img, x + 20, 420, 200, 12, border);
        fill_rect(&mut img, x + 20, 444, 180, 12, border);
    }
    encode_png(img)
}

/// Scenario 4 «Разбор запроса»: latency bar chart with highlighted bottleneck bar.
fn render_perf_png(dark: bool) -> Arc<[u8]> {
    let [bg, card, border, accent, _, warn] = palette(dark);
    let mut img = RgbaImage::from_pixel(960, 680, bg);
    fill_rect(&mut img, 28, 24, 280, 22, accent);
    fill_rect(&mut img, 28, 68, 904, 580, card);
    stroke_rect(&mut img, 28, 68, 904, 580, border);
    let heights = [120, 145, 110, 160, 130, 410, 150, 135, 125, 140, 155, 118];
    for (i, h) in heights.iter().enumerate() {
        let x = 72 + (i as u32) * 68;
        let y = 590 - *h;
        let col = if i == 5 { warn } else { accent };
        fill_rect(&mut img, x, y, 44, *h, col);
    }
    encode_png(img)
}
