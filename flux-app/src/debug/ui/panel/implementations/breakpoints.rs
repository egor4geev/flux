//! The breakpoints in the panel: the list of all of them and, while there is a session, the
//! exceptions its debugger can stop at.

use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, div, px};

use crate::base::components::{self as ui, CheckState};
use crate::base::theme::{self, Theme};
use crate::debug::ui::panel::DebugPanel;
use crate::i18n::tr;

impl DebugPanel {
    pub(in crate::debug::ui::panel) fn render_breakpoints(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(self.render_exceptions(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .text_size(px(theme::TEXT_SM))
                    .child(self.breakpoints.clone()),
            )
            .into_any_element()
    }

    fn render_exceptions(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let debugger = self.debugger.read(cx);
        let live = debugger.session().is_some_and(|it| !it.is_over());
        let exceptions = debugger.exceptions();
        if !live || exceptions.is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        let rows = exceptions
            .into_iter()
            .enumerate()
            .map(|(index, (filter, on))| {
                div()
                    .id(("debug-exception", index))
                    .h(px(24.))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .rounded(px(ui::RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |row| row.bg(ui.hover))
                    .on_mouse_down(MouseButton::Left, ui::keep_focus)
                    .child(ui::small_checkbox(
                        ("debug-exception-on", index),
                        CheckState::from_bool(on),
                        ui,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(tr(&filter.label).to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.debugger.update(cx, |debugger, cx| {
                            debugger.stop_at_exception(&filter.id, !on, cx)
                        })
                    }))
            })
            .collect::<Vec<_>>();
        let part = div()
            .id("debug-exceptions")
            .flex_none()
            .max_h(px(110.))
            .overflow_y_scroll()
            .p(px(6.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_soft)
            .child(
                ui::section_label(tr("Stop at exceptions"), ui)
                    .px(px(7.))
                    .py(px(3.)),
            )
            .children(rows);
        Some(part.into_any_element())
    }
}
