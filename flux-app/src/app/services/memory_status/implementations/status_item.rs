use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, div, px};

use crate::app::services::memory_status::{GlobalMemoryStatus, MemoryStatus};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::base::{components as ui, settings};
use crate::frame::settings_view::{self, Section};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

pub fn init(cx: &mut App) {
    let status = cx.new(|_| MemoryStatus {
        bytes: None,
        timer: None,
    });
    cx.set_global(GlobalMemoryStatus(status.clone()));
    // Every window's status bar shows the value.
    cx.observe_new({
        let status = status.clone();
        move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
            cx.observe(&status, |_, _, cx| cx.notify()).detach();
        }
    })
    .detach();
    status.update(cx, MemoryStatus::follow_setting);
    cx.observe_global::<settings::Settings>(move |cx| {
        status.update(cx, MemoryStatus::follow_setting)
    })
    .detach();
}

/// "640 MB": whole megabytes, as the system's monitor counts them (1 MB = 1024 KB).
pub fn label(bytes: u64) -> String {
    trf("{0} MB", &[&((bytes + (1 << 19)) >> 20)])
}

/// The status bar's item: Flux's memory, while Settings → Memory → Show memory in the status bar
/// is on. A click opens the report in this window.
pub fn status_item(cx: &Context<Workspace>) -> Option<AnyElement> {
    let bytes = cx.try_global::<GlobalMemoryStatus>()?.0.read(cx).bytes?;
    let ui = Theme::ui(cx);
    Some(
        div()
            .flex_none()
            .pr_1()
            .child(
                div()
                    .id("status-memory")
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .tooltip(ui::tooltip(
                        tr("Flux's memory now. Click to open the memory report."),
                        None,
                    ))
                    .on_click(cx.listener(|workspace, _: &ClickEvent, window, cx| {
                        settings_view::open(workspace, Section::Memory, window, cx)
                    }))
                    .child(icon(IconName::Gauge, ui.dim).size(px(13.)))
                    .child(div().whitespace_nowrap().child(label(bytes))),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_shows_whole_megabytes() {
        assert_eq!(label(0), "0 MB");
        assert_eq!(label(640 << 20), "640 MB");
        assert_eq!(label((640 << 20) + (600 << 10)), "641 MB");
        assert_eq!(label((640 << 20) + (400 << 10)), "640 MB");
        assert_eq!(label(1536 << 20), "1536 MB");
    }
}
