use gpui::{
    Bounds, Corners, Hsla, PathBuilder, Pixels, Window, fill, linear_color_stop, linear_gradient,
    point, px, size,
};

use crate::base::theme::UiColors;
use crate::flows::ui::canvas::{PaintedWire, PaintedZone, TempPaintedWire};
use crate::flows::view::geometry::CanvasCamera;

/// Paints the dot grid, dashed semantic zones, gradient cubic Bezier wires, temporary drag wire,
/// and optional live run pulse.
#[allow(clippy::too_many_arguments)]
pub(in crate::flows::ui::canvas) fn paint_canvas_scene(
    bounds: Bounds<Pixels>,
    bg: Hsla,
    is_light: bool,
    ui: UiColors,
    camera: CanvasCamera,
    zones: &[PaintedZone],
    wires: &[PaintedWire],
    temp_wire: Option<TempPaintedWire>,
    has_trace: bool,
    pulse_phase: Option<f32>,
    window: &mut Window,
) {
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    let vw = f32::from(bounds.size.width);
    let vh = f32::from(bounds.size.height);
    if vw <= 1.0 || vh <= 1.0 {
        return;
    }

    // 1. Subtle ambient dot grid anchored to world coordinates (power-of-two spacing cap keeps
    //    quad count low even on large HiDPI displays when zoomed out).
    let mut step = (28.0 * camera.zoom).max(2.0);
    while step < 22.0 {
        step *= 2.0;
    }
    let dot_size = (1.8 * camera.zoom).clamp(1.2, 2.6);
    let dot_alpha = if is_light { 0.22 } else { 0.16 };
    let dot_color = UiColors::tint(ui.text_muted, dot_alpha);
    let start_x = camera.pan_x.rem_euclid(step);
    let start_y = camera.pan_y.rem_euclid(step);
    let mut y = start_y;
    while y < vh {
        let mut x = start_x;
        while x < vw {
            window.paint_quad(fill(
                Bounds::new(
                    point(px(ox + x - dot_size * 0.5), px(oy + y - dot_size * 0.5)),
                    size(px(dot_size), px(dot_size)),
                ),
                dot_color,
            ));
            x += step;
        }
        y += step;
    }

    // 2. Semantic zone backdrops + dashed rounded borders.
    let zone_fill_alpha = if is_light { 0.055 } else { 0.035 };
    let zone_border_alpha = if is_light { 0.28 } else { 0.22 };
    let zone_radius = (16.0 * camera.zoom).clamp(6.0, 24.0);
    for zone in zones {
        let zx = ox + zone.rect.min_x;
        let zy = oy + zone.rect.min_y;
        let zw = zone.rect.width();
        let zh = zone.rect.height();
        if zw < 8.0 || zh < 8.0 {
            continue;
        }
        let mut quad = fill(
            Bounds::new(point(px(zx), px(zy)), size(px(zw), px(zh))),
            UiColors::tint(zone.color, zone_fill_alpha),
        );
        quad.corner_radii = Corners::all(px(zone_radius));
        window.paint_quad(quad);

        let dash_on = (6.0 * camera.zoom).clamp(3.0, 10.0);
        let dash_off = (5.0 * camera.zoom).clamp(2.5, 8.0);
        // A selected group gets a stronger accent border (`groups.rs`).
        let (stroke_w, border) = if zone.selected {
            (1.6, UiColors::tint(ui.accent, 0.9))
        } else {
            (1.0, UiColors::tint(zone.color, zone_border_alpha))
        };
        if let Some(border_path) =
            build_rounded_rect_stroke(zx, zy, zw, zh, zone_radius, stroke_w, &[dash_on, dash_off])
        {
            window.paint_path(border_path, border);
        }
    }

    // 3. Gradient cubic Bezier wires (`PathBuilder::cubic_bezier_to` + `linear_gradient`).
    let halo_color = UiColors::tint(bg, if is_light { 0.85 } else { 0.72 });
    for wire in wires {
        let p0 = point(px(ox + wire.cubic.p0.x), px(oy + wire.cubic.p0.y));
        let c1 = point(px(ox + wire.cubic.c1.x), px(oy + wire.cubic.c1.y));
        let c2 = point(px(ox + wire.cubic.c2.x), px(oy + wire.cubic.c2.y));
        let p3 = point(px(ox + wire.cubic.p3.x), px(oy + wire.cubic.p3.y));

        // Subtle casing halo under the wire so crossing curves stay readable.
        let mut halo = PathBuilder::stroke(px((5.2 * camera.zoom).clamp(3.0, 8.0)));
        halo.move_to(p0);
        halo.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = halo.build() {
            window.paint_path(path, halo_color);
        }

        let dimmed = has_trace && !wire.traced && !wire.hovered;
        let alpha = if dimmed { 0.22 } else { 1.0 };
        let c_from = UiColors::tint(wire.from_color, alpha);
        let c_to = UiColors::tint(wire.to_color, alpha);
        let angle = wire.cubic.gradient_angle_deg();

        if wire.traced {
            let mut glow = PathBuilder::stroke(px((6.5 * camera.zoom).clamp(4.0, 10.0)));
            glow.move_to(p0);
            glow.cubic_bezier_to(p3, c1, c2);
            if let Ok(path) = glow.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        angle,
                        linear_color_stop(UiColors::tint(wire.from_color, 0.24), 0.0),
                        linear_color_stop(UiColors::tint(wire.to_color, 0.24), 1.0),
                    ),
                );
            }
        }

        let width = if wire.traced || wire.hovered {
            (3.2 * camera.zoom).clamp(1.8, 5.0)
        } else {
            (2.2 * camera.zoom).clamp(1.3, 3.6)
        };
        let mut stroke = PathBuilder::stroke(px(width));
        stroke.move_to(p0);
        stroke.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = stroke.build() {
            window.paint_path(
                path,
                linear_gradient(
                    angle,
                    linear_color_stop(c_from, 0.0),
                    linear_color_stop(c_to, 1.0),
                ),
            );
        }

        // Animated pulse beads ONLY while a live/dry run is active.
        if let Some(phase) = pulse_phase
            && wire.traced
        {
            for offset in [0.0_f32, 0.5_f32] {
                let t = (phase + offset).fract();
                let pt = wire.cubic.point_at(t);
                let glow_r = (6.0 * camera.zoom).clamp(3.5, 9.0);
                let core_r = (3.0 * camera.zoom).clamp(2.0, 5.0);
                let mut halo_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - glow_r), px(oy + pt.y - glow_r)),
                        size(px(glow_r * 2.0), px(glow_r * 2.0)),
                    ),
                    UiColors::tint(wire.to_color, 0.38),
                );
                halo_q.corner_radii = Corners::all(px(glow_r));
                window.paint_quad(halo_q);

                let mut core_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - core_r), px(oy + pt.y - core_r)),
                        size(px(core_r * 2.0), px(core_r * 2.0)),
                    ),
                    ui.on_accent,
                );
                core_q.corner_radii = Corners::all(px(core_r));
                window.paint_quad(core_q);
            }
        }
    }

    // 4. Temporary dashed cubic Bezier wire while the user drags from an output port.
    if let Some(tw) = temp_wire {
        let p0 = point(px(ox + tw.cubic.p0.x), px(oy + tw.cubic.p0.y));
        let c1 = point(px(ox + tw.cubic.c1.x), px(oy + tw.cubic.c1.y));
        let c2 = point(px(ox + tw.cubic.c2.x), px(oy + tw.cubic.c2.y));
        let p3 = point(px(ox + tw.cubic.p3.x), px(oy + tw.cubic.p3.y));
        let width = (2.6 * camera.zoom).clamp(1.6, 4.0);
        let mut pb = if tw.snapped && !tw.invalid {
            PathBuilder::stroke(px(width))
        } else {
            let dash = (7.0 * camera.zoom).clamp(4.0, 10.0);
            let gap = (4.5 * camera.zoom).clamp(3.0, 7.0);
            PathBuilder::stroke(px(width)).dash_array(&[px(dash), px(gap)])
        };
        pb.move_to(p0);
        pb.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = pb.build() {
            window.paint_path(path, tw.color);
        }
        let tip_r = (4.5 * camera.zoom).clamp(3.0, 7.0);
        let mut tip = fill(
            Bounds::new(
                point(
                    px(ox + tw.cubic.p3.x - tip_r),
                    px(oy + tw.cubic.p3.y - tip_r),
                ),
                size(px(tip_r * 2.0), px(tip_r * 2.0)),
            ),
            tw.color,
        );
        tip.corner_radii = Corners::all(px(tip_r));
        window.paint_quad(tip);
    }
}

fn build_rounded_rect_stroke(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    stroke_w: f32,
    dash: &[f32],
) -> Option<gpui::Path<Pixels>> {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::stroke(px(stroke_w)).dash_array(&[px(dash[0]), px(dash[1])]);
    pb.move_to(point(px(x + r), px(y)));
    pb.line_to(point(px(x + w - r), px(y)));
    pb.curve_to(point(px(x + w), px(y + r)), point(px(x + w), px(y)));
    pb.line_to(point(px(x + w), px(y + h - r)));
    pb.curve_to(point(px(x + w - r), px(y + h)), point(px(x + w), px(y + h)));
    pb.line_to(point(px(x + r), px(y + h)));
    pb.curve_to(point(px(x), px(y + h - r)), point(px(x), px(y + h)));
    pb.line_to(point(px(x), px(y + r)));
    pb.curve_to(point(px(x + r), px(y)), point(px(x), px(y)));
    pb.close();
    pb.build().ok()
}
