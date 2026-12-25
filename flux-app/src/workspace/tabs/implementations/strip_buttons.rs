//! The buttons at the right end of the center's strip: a new chat, and the menu of the tab in sight.
//! They stand beside the tabs, not among them: the tabs scroll, the buttons stay.

use gpui::prelude::*;
use gpui::{App, ClickEvent, Context, Div, Entity, Window, div, point, px};

use crate::base::actions::OpenSettingsSection;
use crate::base::api::SettingsSection;
use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::find_bar::Deploy;
use crate::base::icons::IconName;
use crate::base::settings;
use crate::base::theme::UiColors;
use crate::editor::Editor;
use crate::editor::diagnostics::ToggleProblems;
use crate::editor::wrap::ToggleSoftWrap;
use crate::i18n::tr;
use crate::workspace::areas::{
    CloseAllTabs, CloseOtherTabs, TabArea, TogglePathToFile, area_entries,
};
use crate::workspace::{TabItem, Workspace};

/// Whether a tab has a line with the path to its file: the text, a picture, a file's changes.
fn has_path(item: &TabItem) -> bool {
    matches!(
        item,
        TabItem::Editor(_) | TabItem::Image(_) | TabItem::Diff(_)
    )
}

/// Soft-Wrap of an editor, where it applies.
fn soft_wrap(editor: &Entity<Editor>, cx: &App) -> Option<bool> {
    let editor = editor.read(cx);
    editor
        .can_toggle_soft_wrap()
        .then(|| editor.soft_wrap_wanted(cx))
}

impl Workspace {
    /// The buttons of an area's strip: the center's own, or the way out of a side area.
    pub(in crate::workspace) fn strip_buttons(
        &self,
        area: TabArea,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let buttons = div().flex_none().flex().items_center().gap_0p5();
        if area != TabArea::Center {
            return buttons.child(self.close_area_button(area, ui, cx));
        }
        // The console on the left has a button of its own.
        let new_chat = crate::agents::enabled(cx) && (self.covered() || !self.left.console_open());
        buttons
            .when(new_chat, |buttons| {
                let keys = ui::shortcut_for(&crate::agents::NewSession, cx);
                buttons.child(
                    ui::icon_button("strip-new-chat", IconName::Plus, ui)
                        .tooltip(ui::tooltip(tr("New chat"), keys))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(crate::agents::NewSession), cx)
                        }),
                )
            })
            .child(
                ui::icon_button("strip-menu", IconName::More, ui)
                    .tooltip(ui::tooltip(tr("Actions"), None))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                        this.open_strip_menu(event, window, cx)
                    })),
            )
    }

    /// "…": what the tab in sight in the center can do, and the switches of its view.
    fn open_strip_menu(&mut self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.enter_area(TabArea::Center, true, window, cx);
        let Some(item) = self.active_item() else {
            return;
        };
        let area = self.tabs[self.active].area;
        let strip = self.tab_strip.of(TabArea::Center).scroll.bounds();
        let position = point(event.position().x - px(14.), strip.bottom() + px(2.));
        let closable = self.closable();
        let editor = item.editor().cloned();
        let path_shown = has_path(&item).then(|| settings::panels(cx).breadcrumbs);
        let wrap = editor.as_ref().and_then(|editor| soft_wrap(editor, cx));
        let problems = match self.problems_open {
            true => tr("Hide Problems"),
            false => tr("Show Problems"),
        };
        let menu = cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx);
            if editor.is_some() {
                menu = menu
                    .entry(tr("Find in File"), Deploy)
                    .icon(IconName::Search)
                    .entry(problems, ToggleProblems)
                    .icon(IconName::Warning);
            }
            menu = area_entries(menu.separator(), area).separator();
            if let Some(shown) = path_shown {
                menu = menu.check_entry(tr("Path to File"), shown, TogglePathToFile);
            }
            if let Some(on) = wrap {
                menu = menu.check_entry(tr("Soft-Wrap"), on, ToggleSoftWrap);
            }
            menu = menu
                .separator()
                .entry_if(
                    !closable.others.is_empty(),
                    tr("Close Other Tabs"),
                    CloseOtherTabs,
                )
                .entry_if(!closable.all.is_empty(), tr("Close All Tabs"), CloseAllTabs);
            if editor.is_some() {
                let settings = OpenSettingsSection(SettingsSection::Editor);
                menu = menu
                    .entry(tr("Editor Settings…"), settings)
                    .icon(IconName::Settings);
            }
            menu
        });
        self.show_menu(menu, position, window, cx);
    }
}
