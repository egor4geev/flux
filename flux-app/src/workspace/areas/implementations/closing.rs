use gpui::{Context, EntityId, Window};

use crate::workspace::{CloseTab, Workspace};

impl Workspace {
    /// Closes several tabs. The documents with unsaved changes are asked about first, one by one,
    /// as closing each would; canceled, all the tabs stay. The others ask for themselves (a merge,
    /// a terminal with a running command).
    pub(in crate::workspace::areas) fn close_tabs(
        &mut self,
        places: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.closing || places.is_empty() {
            return;
        }
        let ids: Vec<EntityId> = places
            .iter()
            .map(|index| self.tabs[*index].item.entity_id())
            .collect();
        let editors = places
            .iter()
            .filter_map(|index| self.tabs[*index].item.editor().cloned())
            .collect();
        let confirm = self.confirm(editors, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !confirm.await {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                for id in ids {
                    let Some(index) = this.index_of_item(id) else {
                        continue;
                    };
                    match this.tabs[index].item.clone() {
                        // Its changes are saved or let go by now.
                        item if item.editor().is_some() => this.remove_tab_at(index, window, cx),
                        item => this.close_item(item, window, cx),
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// ⌘W. In the center left empty beside open areas there is nothing to close: the keyboard goes
    /// back to them, and the window stays.
    pub(in crate::workspace) fn close_tab_or_leave(
        &mut self,
        action: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_item().is_none() && !self.tabs.is_empty() {
            self.step_area(1, window, cx);
        } else {
            self.close_active_tab(action, window, cx);
        }
    }
}
