use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Corner, FontWeight, MouseButton, Pixels, Window, div, point, px,
};

use crate::agents::ui::region_status::{RegionPopover, mark, status_bar_verdict, tooltip_text};
use crate::base::components as ui;
use crate::base::region_guard::{self, Verdict};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

const WIDTH: f32 = 320.;

/// Between the status item and the popover above it.
const ANCHOR_GAP: f32 = 6.;

/// The status item: its height and the flag's size in it.
const ITEM_HEIGHT: f32 = 20.;

const ITEM_FLAG: f32 = 14.;

// --- The status item ---

/// The status bar's item: the flag, country code, and how many agents are available (mockup `01`);
/// `None` when the check is off for all enabled agents.
pub fn status_item(cx: &App) -> Option<AnyElement> {
    let factories = crate::base::agent_registry::enabled_factories(cx);
    let verdicts: Vec<(String, Verdict)> = factories
        .iter()
        .map(|f| {
            let id = f.descriptor().id.as_str().to_string();
            let v = region_guard::verdict_for(&id, cx);
            (id, v)
        })
        .collect();
    if verdicts.is_empty() || verdicts.iter().all(|(_, v)| *v == Verdict::Off) {
        return None;
    }
    let verdict = status_bar_verdict(cx);
    let allowed_count = verdicts.iter().filter(|(_, v)| v.allows()).count();
    let blocked_count = verdicts.iter().filter(|(_, v)| v.blocks()).count();
    let total = verdicts.len();
    let ui = Theme::ui(cx);
    let any_blocked = blocked_count > 0;
    let color = if any_blocked {
        ui.error
    } else if allowed_count > 0 {
        ui.success
    } else {
        ui.text_muted
    };
    let code = match &verdict {
        Verdict::Allowed(check) | Verdict::Blocked(check) => check.location.country.clone(),
        Verdict::Unknown(_) => "?".to_string(),
        Verdict::Off | Verdict::Checking => "…".to_string(),
    };
    let summary = if any_blocked && allowed_count == 0 {
        tr("blocked").to_string()
    } else if any_blocked {
        trf("{0} of {1} available", &[&allowed_count, &total])
    } else if allowed_count > 0 {
        crate::i18n::trn(allowed_count, "{n} agent available", "{n} agents available")
    } else {
        tr("checking…").to_string()
    };
    let size = match verdict {
        Verdict::Allowed(_) | Verdict::Blocked(_) => ITEM_FLAG,
        _ => 13.,
    };
    let hover = if any_blocked {
        UiColors::tint(ui.error, 0.24)
    } else {
        ui.hover
    };
    let was_open = Rc::new(Cell::new(false));
    let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let item = div()
        .id("region-status")
        .flex_none()
        .h(px(ITEM_HEIGHT))
        .px(px(7.))
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(ITEM_HEIGHT / 2.))
        .when(any_blocked, |item| {
            item.bg(UiColors::tint(ui.error, 0.14))
                .font_weight(FontWeight::MEDIUM)
        })
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .tooltip(|window, cx| ui::tooltip(tooltip_text(&status_bar_verdict(cx)), None)(window, cx))
        .capture_any_mouse_down({
            let was_open = was_open.clone();
            move |_, window, cx| was_open.set(popover_open(window, cx))
        })
        .on_mouse_down(MouseButton::Left, {
            let bounds = bounds.clone();
            move |_, window, cx| {
                cx.stop_propagation();
                if !was_open.get() {
                    open_popover(bounds.get(), window, cx);
                }
            }
        })
        .children(mark(&verdict, size, "region-status-pulse", ui))
        .child(div().text_color(ui.foreground).child(code))
        .child(div().text_color(color).child(format!("· {summary}")));
    Some(
        div()
            .flex_none()
            .on_children_prepainted(move |children, _, _| bounds.set(children.first().copied()))
            .child(item)
            .into_any_element(),
    )
}

/// The window's popover is the country's.
fn popover_open(window: &Window, cx: &App) -> bool {
    window
        .root::<Workspace>()
        .flatten()
        .is_some_and(|workspace| workspace.read(cx).modal_is::<RegionPopover>())
}

/// Opens the popover above the status item (`item` — where it was drawn), its right edge at the
/// item's.
fn open_popover(item: Option<Bounds<Pixels>>, window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    workspace.update(cx, |workspace, cx| {
        workspace.toggle_modal(window, cx, RegionPopover::new);
        match item {
            Some(item) => workspace.anchor_modal_at(
                point(item.right(), item.top() - px(ANCHOR_GAP)),
                Corner::BottomRight,
            ),
            None => workspace.anchor_modal(crate::base::popup::window_middle(window, WIDTH)),
        }
    });
}
