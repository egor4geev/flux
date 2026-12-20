use crate::app::model::updates::Phase;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Window, div, px, relative};

use crate::app::ui::updates::{CancelUpdate, RestartToUpdate, ShowReleaseNotes, updates};
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion::TransitionExt;
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- The status bar ---

/// The download in the status bar: «Flux 0.2.0 · 42 %» over a thin bar, then «Restart to update»;
/// a click opens Cancel (or Restart Now) under it.
pub fn status_item(cx: &Context<Workspace>) -> Option<AnyElement> {
    let updates = updates(cx)?;
    let ui = Theme::ui(cx);
    let (icon_name, color, label, fraction, tooltip) = match updates.read(cx).phase() {
        Phase::Idle => return None,
        Phase::Downloading {
            version,
            done,
            total,
            ..
        } => {
            let fraction = if *total > 0 {
                (*done as f32 / *total as f32).clamp(0., 1.)
            } else {
                0.
            };
            (
                IconName::Download,
                ui.accent_text,
                format!("Flux {version} · {}%", (fraction * 100.).floor() as u32),
                Some(fraction),
                trf("Downloading Flux {0}", &[version]),
            )
        }
        Phase::Preparing { version } => (
            IconName::Download,
            ui.accent_text,
            tr("Checking the update…").to_string(),
            Some(1.),
            trf("Checking the download of Flux {0}", &[version]),
        ),
        Phase::Ready(prepared) => (
            IconName::Update,
            ui.success,
            tr("Restart to update").to_string(),
            None,
            trf("Flux {0} installs when Flux restarts", &[&prepared.version]),
        ),
    };
    let bar = fraction.map(|fraction| {
        div()
            .absolute()
            .left(px(6.))
            .right(px(6.))
            .bottom(px(1.))
            .h(px(2.))
            .rounded(px(1.))
            .bg(ui.input_border)
            // The download comes in steps: the bar glides from one to the next (`crate::base::motion`).
            .child(
                div()
                    .h_full()
                    .rounded(px(1.))
                    .bg(ui.accent)
                    .with_transition(
                        "download-fill",
                        fraction,
                        crate::base::motion::SMOOTH,
                        |fill, fraction| fill.w(relative(fraction)),
                    ),
            )
    });
    Some(
        div()
            .flex_none()
            .pr_1()
            .child(
                div()
                    .id("status-update")
                    .relative()
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(color)
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(tooltip, None))
                    .on_click(cx.listener(|workspace, event: &ClickEvent, window, cx| {
                        open_status_menu(workspace, event, window, cx)
                    }))
                    .child(icon(icon_name, color).size(px(13.)))
                    .child(div().whitespace_nowrap().child(label))
                    .children(bar),
            )
            .into_any_element(),
    )
}

/// The status item's menu: Cancel while downloading, Restart Now once ready.
fn open_status_menu(
    workspace: &mut Workspace,
    event: &ClickEvent,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(updates) = updates(cx) else {
        return;
    };
    let phase = updates.read(cx).phase().clone();
    let menu = cx.new(|cx| {
        let menu = crate::base::context_menu::ContextMenu::new(window, cx);
        match phase {
            Phase::Downloading { .. } | Phase::Preparing { .. } => {
                menu.entry(tr("Cancel Update"), CancelUpdate)
            }
            Phase::Ready(_) => menu
                .entry(tr("Restart Now"), RestartToUpdate)
                .entry(tr("What's New"), ShowReleaseNotes),
            Phase::Idle => menu,
        }
    });
    // Above the status bar, as its other popups: the menu opens upwards from the click.
    let position = event.position();
    let position = gpui::point(
        position.x,
        position.y
            - px(if matches!(phase, Phase::Ready(_)) {
                74.
            } else {
                44.
            }),
    );
    workspace.show_menu(menu, position, window, cx);
}
