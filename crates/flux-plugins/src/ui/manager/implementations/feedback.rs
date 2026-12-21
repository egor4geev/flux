pub(crate) use crate::PluginReport;
use crate::base::theme::UiColors;
use crate::i18n::tr;
use gpui::prelude::*;
use gpui::{AnyElement, div};

/// «Report an Issue»: a link among the facts of a plugin's Overview (Settings → Plugins, the
/// Marketplace), as JetBrains' plugin pages list the bug tracker; `None` when the plugin has nowhere
/// to report to.
pub fn report_issue_link(
    id: &'static str,
    plugin: PluginReport,
    ui: UiColors,
) -> Option<AnyElement> {
    plugin.reportable().then(|| {
        div()
            .id(id)
            .text_color(ui.accent_text)
            .cursor_pointer()
            .hover(|style| style.underline())
            .on_click(move |_, _, cx| (cx.global::<crate::PluginHost>().report)(&plugin, cx))
            .child(tr("Report an Issue"))
            .into_any_element()
    })
}
