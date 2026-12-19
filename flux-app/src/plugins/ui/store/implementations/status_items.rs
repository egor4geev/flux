use gpui::prelude::*;
use gpui::{AnyElement, App, SharedString, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::theme::Theme;
use crate::workspace::Workspace;

/// The plugins' status bar items: dim text, a tooltip, a click runs the item's command.
pub(crate) fn status_bar_items(workspace: &Workspace, cx: &App) -> Option<AnyElement> {
    let ui = Theme::ui(cx);
    let items = workspace.plugins.read(cx).status_items();
    if items.is_empty() {
        return None;
    }
    // Where each item was drawn: a plugin's picker opens above it (part 10.3).
    let keys: Vec<(SharedString, SharedString)> = items
        .iter()
        .map(|item| (item.plugin.clone(), item.id.clone()))
        .collect();
    let items = items.iter().map(|item| {
        let command = item.command.clone();
        // Keyed by the plugin and the item: an item coming fades in, its neighbours stay as they
        // are (`crate::base::motion`).
        let key = gpui::ElementId::NamedChild(
            Box::new(gpui::ElementId::Name(item.plugin.clone())),
            item.id.clone(),
        );
        let element = div()
            .id(key.clone())
            .flex_none()
            .h(px(20.))
            .px_1()
            .flex()
            .items_center()
            .rounded(px(RADIUS_SM))
            .whitespace_nowrap()
            .text_color(ui.dim)
            .when_some(item.tooltip.clone(), |item, tooltip| {
                item.tooltip(ui::tooltip(tooltip, None))
            })
            .when_some(command, |item, command| {
                item.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(command.clone()), cx)
                    })
            })
            .child(item.text.clone());
        crate::base::motion::Appear::fade().apply(
            gpui::ElementId::NamedChild(Box::new(key), "appear".into()),
            element,
        )
    });
    Some(
        div()
            .flex_none()
            .pr_1()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(crate::base::theme::TEXT_SM))
            .on_children_prepainted(move |bounds, window, cx| {
                crate::plugins::picker::record_status_items(&keys, &bounds, window, cx)
            })
            .children(items)
            .into_any_element(),
    )
}
