//! Drawing pictures: their source, their box, the placeholder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, SharedString, Window, div, img, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, UiColors};
use crate::editor::ui::markdown_preview::{
    Ctx, Destination, Dimension, Image, element_id, resolve,
};

/// A row of pictures: a local file at its size within the column (`width` as written), a picture
/// from the web as its description.
pub(in crate::editor::ui::markdown_preview) fn render_images(
    images: &[Image],
    centered: bool,
    id: u64,
    ctx: &Rc<Ctx>,
    ui: UiColors,
) -> AnyElement {
    let column = ctx.column();
    div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_end()
        .gap(px(8.))
        .when(centered, |row| row.justify_center())
        .children(images.iter().enumerate().map(|(n, image)| {
            let destination = resolve(&image.src, ctx.dir.as_deref());
            let picture = match &destination {
                Some(Destination::File(path, _)) => {
                    let (width, height) = picture_box(image, column);
                    let alt = SharedString::from(image.alt.clone());
                    // Into its box as it loads: by when the model saw it come, so a row the list
                    // draws again doesn't replay it.
                    let since = ctx.pictures.borrow().get(path).copied();
                    let shown = match since {
                        Some(since) => motion::progress(since, motion::FADE),
                        None if motion::enabled() => 0.,
                        None => 1.,
                    };
                    img(picture_source(path.clone(), ctx.pictures.clone()))
                        .w(px(width))
                        .when_some(height, |picture, height| picture.h(px(height)))
                        .rounded(px(RADIUS_SM))
                        .when(shown < 1., |picture| picture.opacity(shown))
                        .with_fallback(move || placeholder(alt.clone(), ui))
                        .into_any_element()
                }
                _ => placeholder(
                    SharedString::from(if image.alt.is_empty() {
                        image.src.clone()
                    } else {
                        image.alt.clone()
                    }),
                    ui,
                ),
            };
            // A click goes where the picture links to, or opens the picture itself.
            let target = image
                .link
                .as_deref()
                .and_then(|link| resolve(link, ctx.dir.as_deref()))
                .or(destination);
            let ctx = ctx.clone();
            div()
                .id(element_id(id + 500 + n as u64))
                .flex_none()
                .max_w_full()
                .when_some(target, |picture, target| {
                    picture
                        .cursor_pointer()
                        .on_click(move |_, window, cx| ctx.follow(&target, window, cx))
                })
                .when(!image.alt.is_empty(), |picture| {
                    picture.tooltip(ui::tooltip(image.alt.clone(), None))
                })
                .child(picture)
        }))
        .into_any_element()
}

/// A local picture as an image source that notes in `pictures` when it is first there (loaded,
/// or failed — its placeholder fades in as well), asking for frames while it fades in.
fn picture_source(
    path: PathBuf,
    pictures: Rc<RefCell<HashMap<PathBuf, Instant>>>,
) -> gpui::ImageSource {
    let resource = gpui::Resource::Path(Arc::from(path.as_path()));
    gpui::ImageSource::from(move |window: &mut Window, cx: &mut App| {
        let data = window.use_asset::<gpui::ImgResourceLoader>(&resource, cx);
        if data.is_some() {
            let since = *pictures
                .borrow_mut()
                .entry(path.clone())
                .or_insert_with(Instant::now);
            if motion::running(since, motion::FADE) {
                window.request_animation_frame();
            }
        }
        data
    })
}

/// The size a picture is shown at in a column `column` px wide: its `width` (pixels or a share),
/// otherwise its own, never wider than the column; the height by its proportions (`None` while
/// they are unknown).
pub fn picture_box(image: &Image, column: f32) -> (f32, Option<f32>) {
    let own = image.size;
    let wanted = match image.width {
        Some(Dimension::Percent(percent)) => column * percent / 100.,
        Some(Dimension::Pixels(pixels)) => pixels,
        None => own.map_or(column, |(width, _)| width),
    };
    let width = wanted.min(column).max(1.);
    let height = match own {
        Some((own_width, own_height)) if own_width > 0. => Some(width * own_height / own_width),
        _ => image.height,
    };
    (width, height)
}

/// A picture that can't be shown (from the web, missing): its description in a quiet frame.
fn placeholder(label: SharedString, ui: UiColors) -> AnyElement {
    div()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.divider)
        .bg(UiColors::tint(ui.foreground, 0.04))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(icon(IconName::Globe, ui.dim).size(px(13.)))
        .child(label)
        .into_any_element()
}
