//! The problems' item in the status bar.

use gpui::prelude::FluentBuilder;
use gpui::{
    Hsla, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
    px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::editor::Editor;
use crate::editor::model::diagnostics::NextProblem;
use crate::i18n::trf;

/// Error and warning counts of the active document for the status bar; a click goes to the next
/// problem.
pub fn status_item(editor: &Editor, ui: UiColors) -> Option<impl IntoElement + use<>> {
    let (errors, warnings) = editor.diagnostics.counts();
    if errors + warnings == 0 {
        return None;
    }
    let count = |name: IconName, color: Hsla, count: usize| {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(icon(name, color).size(px(13.)))
            .child(count.to_string())
    };
    let tooltip = trf("Errors: {0} · Warnings: {1}", &[&errors, &warnings]);
    // It fades in as the first problem comes (`crate::base::motion`).
    Some(
        crate::base::motion::Appear::fade().apply(
            "diagnostics-status-appear",
            div()
                .id("diagnostics-status")
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_1p5()
                .h(px(20.))
                .rounded(px(ui::RADIUS_SM))
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .when(errors > 0, |item| {
                    item.child(count(IconName::Error, ui.error, errors))
                })
                .when(warnings > 0, |item| {
                    item.child(count(IconName::Warning, ui.warning, warnings))
                })
                .tooltip(ui::tooltip(tooltip, Some("F2".into())))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NextProblem), cx)),
        ),
    )
}
