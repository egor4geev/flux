//! The frames of the plugins' windows over the app: a dialog's and a large window's.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, MouseButton, SharedString, Svg, Window,
    div, px, svg,
};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::sheet;
use crate::base::theme::{Theme, UiColors};
use crate::i18n::tr;
use crate::ui::dialog::{DialogFrame, PluginDialog};

/// Between a window and the sides of Flux's own.
const MARGIN: f32 = 20.;

/// A window this wide is a place to work in: the low head of Settings and of the log. A smaller one
/// has a dialog's, with a larger title.
const WORKPLACE: f32 = 960.;

impl PluginDialog {
    /// The window's surface with its head; the view goes under it.
    pub(in crate::ui::dialog) fn framed(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let tools = self
            .view
            .update(cx, |view, cx| view.header_tools(window, cx));
        let title = self.view.read(cx).title();
        let room = f32::from(window.viewport_size().width) - 2. * MARGIN;
        let tallest = ui::dialog_height(f32::MAX, window);
        let close = ui::icon_button("plugin-dialog-close", IconName::Close, ui)
            .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.dismiss(cx)))
            .into_any_element();
        let ends = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.))
            .children(tools.after)
            .child(close)
            .into_any_element();
        let starts = |icon: Svg| {
            let beside = div().flex_none().flex().items_center();
            beside.gap(px(6.)).children(tools.before).child(icon)
        };
        let surface = ui::window(ui)
            // Clicks on the window stay on it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        match &self.frame {
            DialogFrame::Dialog { icon } => surface
                .w(px(sheet::WIDTH.min(room)))
                .max_h(px(tallest))
                // A gallery (a profile's media) scrolls by itself in the height a dialog may have.
                .when(self.view.read(cx).fills_dialog(), |dialog| {
                    dialog.h(px(tallest))
                })
                .child(sheet::head(
                    starts(mark(icon, ui.accent_text, sheet::MARK)),
                    &title,
                    Some(ends),
                )),
            DialogFrame::Window {
                width,
                height,
                icon,
            } => surface
                .w(px(width.min(room)))
                .h(px(height.min(tallest)))
                .child(match *width >= WORKPLACE {
                    true => low_head(
                        starts(mark(icon, ui.text_muted, 17.)),
                        title,
                        tools.beside,
                        ends,
                        ui,
                    ),
                    false => titled_head(
                        starts(mark(icon, ui.accent_text, 22.)),
                        title,
                        tools.beside,
                        ends,
                        ui,
                    ),
                }),
        }
    }
}

fn mark(icon: &SharedString, color: Hsla, size: f32) -> Svg {
    svg()
        .flex_none()
        .path(icon.clone())
        .size(px(size))
        .text_color(color)
}

/// The head of Settings and of the log.
fn low_head(
    mark: Div,
    title: SharedString,
    beside: Vec<AnyElement>,
    ends: AnyElement,
    ui: UiColors,
) -> Div {
    div()
        .flex_none()
        .h(px(46.))
        .pl_4()
        .pr(px(10.))
        .flex()
        .items_center()
        .gap(px(9.))
        .bg(ui.island)
        .rounded_t(px(ui::RADIUS_XL - 1.))
        .border_b_1()
        .border_color(ui.divider)
        .child(mark)
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(beside)
        .child(div().flex_1())
        .child(ends)
}

/// The title of a dialog, larger, and whose window it is: Flux's own have no such word.
fn titled_head(
    mark: Div,
    title: SharedString,
    beside: Vec<AnyElement>,
    ends: AnyElement,
    ui: UiColors,
) -> Div {
    div()
        .flex_none()
        .min_h(px(58.))
        .pl(px(21.))
        .pr(px(15.))
        .pt(px(15.))
        .pb(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(ui.divider)
        .child(mark)
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(18.))
                .line_height(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .flex_none()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(ui::RADIUS_XS))
                .border_1()
                .border_color(ui.divider)
                .text_size(px(11.))
                .text_color(ui.text_muted)
                .child(tr("Plugin")),
        )
        .children(beside)
        .child(div().flex_1())
        .child(ends)
}
