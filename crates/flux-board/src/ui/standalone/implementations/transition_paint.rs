//! Paint-only flying card overlay for opening and closing [`StandaloneBoard`] transitions.
//! Reads post-flexbox `page_bounds` in the paint phase so frame 1 starts at exact window geometry
//! without any layout shift or aspect-ratio stretching.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use flux_base::components as ui;
use flux_base::motion;
use flux_base::theme::UiColors;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ContentMask, Corners, Edges, Hsla, Pixels, RenderImage, Window, canvas,
    div, fill, point, px, quad, size,
};

use crate::model::implementations::standalone_session::fit_phone_frame;
use crate::ui::standalone::enums::standalone_motion_phase::{
    StandaloneMotionPhase, TargetRectLookup,
};
use crate::ui::standalone::implementations::standalone_motion::{
    interpolate_bounds, interpolate_card, interpolate_image_bounds,
};
use crate::ui::standalone::structs::standalone_board::StandaloneBoard;

const BAR_HEIGHT: f32 = 44.;

impl StandaloneBoard {
    /// Renders the flying surface card during `Opening` or `Closing` when a source/target rect is
    /// known. Runs purely in the paint phase using post-flexbox `page_bounds`.
    pub(in crate::ui::standalone) fn render_transition_overlay(
        &self,
        ui: UiColors,
    ) -> Option<AnyElement> {
        let board = self.session.current()?;
        let phone = self.session.is_phone_layout();
        let phone_aspect = phone.then(|| board.aspect_size.unwrap_or((390, 760)));
        let target_radius = if phone { 26. } else { 0. };
        let surface_bg = if board.is_site {
            gpui::white()
        } else if phone {
            ui.island
        } else {
            ui.editor
        };
        let snapshot = self.snapshot.clone();
        let page_bounds = self.page_bounds.clone();
        let last_card = self.motion.last_card.clone();
        let progress = self.motion.progress.clamp(0., 1.);

        match &self.motion.phase {
            StandaloneMotionPhase::Opening {
                from: Some((origin_bounds, origin_radius)),
                ..
            } => {
                let origin_bounds = *origin_bounds;
                let origin_radius = *origin_radius;
                Some(paint_opening_canvas(
                    origin_bounds,
                    origin_radius,
                    target_radius,
                    phone_aspect,
                    progress,
                    surface_bg,
                    ui,
                    snapshot,
                    page_bounds,
                    last_card,
                ))
            }
            StandaloneMotionPhase::Closing {
                from: Some((from_bounds, from_radius)),
                target,
                ..
            } => {
                let from_bounds = *from_bounds;
                let from_radius = *from_radius;
                let target = target.clone();
                Some(paint_closing_canvas(
                    from_bounds,
                    from_radius,
                    phone,
                    progress,
                    surface_bg,
                    ui,
                    snapshot,
                    target,
                ))
            }
            _ => None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_opening_canvas(
    origin_bounds: Bounds<Pixels>,
    origin_radius: f32,
    target_radius: f32,
    phone_aspect: Option<(u32, u32)>,
    progress: f32,
    surface_bg: Hsla,
    ui: UiColors,
    snapshot: Option<Arc<RenderImage>>,
    page_bounds: Rc<Cell<Bounds<Pixels>>>,
    last_card: crate::ui::standalone::structs::standalone_motion::PaintedCardCell,
) -> AnyElement {
    let phone = phone_aspect.is_some();
    canvas(
        |_, _, _| {},
        move |root_bounds, _, window, _| {
            let stage = resolved_stage_bounds(page_bounds.get(), root_bounds, phone_aspect);
            let (card_rect, card_radius) =
                interpolate_card(origin_bounds, origin_radius, stage, target_radius, progress);
            let image_rect = snapshot.as_ref().map(|img| {
                interpolate_image_bounds(origin_bounds, stage, img.size(0), phone, progress)
            });
            let frame_rect = visual_card_rect(card_rect, image_rect, phone);
            last_card.set(Some((frame_rect, card_radius)));
            let chrome_fade = if phone {
                1.
            } else {
                (1. - progress * 1.4).clamp(0., 1.)
            };
            paint_flying_card(
                window,
                frame_rect,
                card_radius,
                surface_bg,
                ui,
                snapshot.clone(),
                image_rect,
                chrome_fade,
                phone,
            );
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn paint_closing_canvas(
    from_bounds: Bounds<Pixels>,
    from_radius: f32,
    phone: bool,
    progress: f32,
    surface_bg: Hsla,
    ui: UiColors,
    snapshot: Option<Arc<RenderImage>>,
    target: Option<TargetRectLookup>,
) -> AnyElement {
    let card_opacity = if target.is_some() {
        motion::lerp(1., 0.94, progress)
    } else {
        1. - progress
    };
    div()
        .absolute()
        .inset_0()
        .opacity(card_opacity)
        .child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let (card_rect, card_radius, chrome_fade, image_rect) =
                        if let Some((to_bounds, to_radius)) = target.as_ref().and_then(|f| f()) {
                            let (rect, radius) = interpolate_card(
                                from_bounds,
                                from_radius,
                                to_bounds,
                                to_radius,
                                progress,
                            );
                            let img_rect = snapshot.as_ref().map(|img| {
                                interpolate_image_bounds(
                                    to_bounds,
                                    from_bounds,
                                    img.size(0),
                                    phone,
                                    1. - progress,
                                )
                            });
                            let frame_rect = visual_card_rect(rect, img_rect, phone);
                            let fade = if phone {
                                1.
                            } else {
                                (progress * 1.4).clamp(0., 1.)
                            };
                            (frame_rect, radius, fade, img_rect)
                        } else {
                            let shrunk = Bounds::centered_at(
                                from_bounds.center(),
                                from_bounds
                                    .size
                                    .map(|v| v * motion::lerp(1., 0.96, progress)),
                            );
                            let img_rect = snapshot.as_ref().map(|img| {
                                let start = if phone {
                                    gpui::ObjectFit::Cover.get_bounds(from_bounds, img.size(0))
                                } else {
                                    gpui::ObjectFit::Contain.get_bounds(from_bounds, img.size(0))
                                };
                                let end = if phone {
                                    gpui::ObjectFit::Cover.get_bounds(shrunk, img.size(0))
                                } else {
                                    gpui::ObjectFit::Contain.get_bounds(shrunk, img.size(0))
                                };
                                interpolate_bounds(start, end, progress)
                            });
                            (
                                shrunk,
                                motion::lerp(from_radius, from_radius.max(10.), progress),
                                1. - progress,
                                img_rect,
                            )
                        };
                    paint_flying_card(
                        window,
                        card_rect,
                        card_radius,
                        surface_bg,
                        ui,
                        snapshot.clone(),
                        image_rect,
                        chrome_fade,
                        phone,
                    );
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

fn visual_card_rect(
    card_rect: Bounds<Pixels>,
    image_rect: Option<Bounds<Pixels>>,
    phone: bool,
) -> Bounds<Pixels> {
    if phone {
        return card_rect;
    }
    let Some(img) = image_rect else {
        return card_rect;
    };
    let clipped = card_rect.intersect(&img);
    if f32::from(clipped.size.width) > 1. && f32::from(clipped.size.height) > 1. {
        clipped
    } else {
        card_rect
    }
}

fn resolved_stage_bounds(
    measured: Bounds<Pixels>,
    root: Bounds<Pixels>,
    phone_aspect: Option<(u32, u32)>,
) -> Bounds<Pixels> {
    if f32::from(measured.size.width) > 1. && f32::from(measured.size.height) > 1. {
        return measured;
    }
    let h = (f32::from(root.size.height) - BAR_HEIGHT).max(1.);
    let full = Bounds::new(
        root.origin + point(px(0.), px(BAR_HEIGHT)),
        size(root.size.width, px(h)),
    );
    if let Some(aspect) = phone_aspect {
        let (pw, ph) = fit_phone_frame(
            aspect,
            f32::from(full.size.width),
            f32::from(full.size.height),
        );
        return Bounds::centered_at(full.center(), size(px(pw), px(ph)));
    }
    full
}

#[allow(clippy::too_many_arguments)]
fn paint_flying_card(
    window: &mut Window,
    card_rect: Bounds<Pixels>,
    card_radius: f32,
    surface_bg: Hsla,
    ui: UiColors,
    snapshot: Option<Arc<RenderImage>>,
    image_rect: Option<Bounds<Pixels>>,
    chrome_fade: f32,
    phone: bool,
) {
    if f32::from(card_rect.size.width) <= 1. || f32::from(card_rect.size.height) <= 1. {
        return;
    }
    let radii = Corners::all(px(card_radius));
    if chrome_fade > 0.01 {
        let shadows: Vec<_> = ui::popover_shadow(ui)
            .into_iter()
            .map(|mut s| {
                s.color.a *= chrome_fade;
                s
            })
            .collect();
        window.paint_shadows(card_rect, radii, &shadows);
    }
    window.paint_quad(fill(card_rect, surface_bg).corner_radii(radii));
    if let (Some(img), Some(img_rect)) = (snapshot, image_rect) {
        window.with_content_mask(Some(ContentMask { bounds: card_rect }), |window| {
            let _ = window.paint_image(img_rect, radii, img, 0, false);
        });
    }
    if chrome_fade > 0.01 {
        let mut border = if phone {
            ui.island_border
        } else {
            ui.elevated_border
        };
        border.a *= chrome_fade;
        window.paint_quad(quad(
            card_rect,
            radii,
            gpui::transparent_black(),
            Edges::all(px(1.)),
            border,
            gpui::BorderStyle::Solid,
        ));
    }
}
