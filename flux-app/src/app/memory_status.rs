//! Flux's memory in the status bar (release 0.9.0): off by default, turned on in Settings →
//! Memory. One value for the whole app, read every [`TICK`] by one timer (not one per window) with
//! a single cheap call ([`flux_platform::memory::of_pid`]); every window's status bar shows it, and
//! a click opens the memory report in that window. Turned off, the timer stops and the item goes
//! at once.

use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, Global, Task, div, prelude::*,
    px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::frame::settings_view::{self, Section};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// How often the value is read while the item shows.
const TICK: Duration = Duration::from_secs(5);

/// The value every status bar shows, and the timer that reads it while the setting is on.
pub struct MemoryStatus {
    /// Flux's memory, as the system's monitor shows it; `None` while off, or where the system
    /// won't tell.
    bytes: Option<u64>,
    timer: Option<Task<()>>,
}

struct GlobalMemoryStatus(Entity<MemoryStatus>);

impl Global for GlobalMemoryStatus {}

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

impl MemoryStatus {
    /// The timer runs while the setting is on; off, the value is dropped and the item goes.
    fn follow_setting(&mut self, cx: &mut Context<Self>) {
        let on = settings::memory_in_status_bar(cx);
        if on == self.timer.is_some() {
            return;
        }
        if !on {
            self.timer = None;
            self.bytes = None;
            cx.notify();
            return;
        }
        self.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                let read = this.update(cx, |this, cx| {
                    let bytes = flux_platform::memory::of_pid(std::process::id());
                    if bytes != this.bytes {
                        this.bytes = bytes;
                        cx.notify();
                    }
                });
                if read.is_err() {
                    return;
                }
                cx.background_executor().timer(TICK).await;
            }
        }));
    }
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
