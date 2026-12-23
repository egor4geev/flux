use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, KeyDownEvent, ScrollHandle,
    Window,
};

use crate::base::icon_themes;
use crate::base::theme::{self, Theme, UiColors};
use crate::search::ui::quick_switch::{
    Back, Confirm, Dismiss, Kept, LEVELS, Level, Open, QuickSwitch, SelectNext, SelectPrevious,
    digit_row,
};

impl EventEmitter<DismissEvent> for QuickSwitch {}

impl Focusable for QuickSwitch {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl QuickSwitch {
    pub(in crate::search::ui::quick_switch) fn new(level: Level, cx: &mut Context<Self>) -> Self {
        let release = cx.on_release(|this, cx| this.restore(cx));
        let themes = theme::available(cx)
            .into_iter()
            .map(|info| {
                let swatch = theme::by_name(&info.name, cx).map(|theme| swatch(&theme.ui));
                (info, swatch)
            })
            .collect();
        let mut this = Self {
            focus_handle: cx.focus_handle(),
            level: Level::Root,
            selected: 0,
            root_selected: 0,
            scroll: ScrollHandle::new(),
            themes,
            icon_sets: icon_themes::available(),
            current_theme: Theme::get(cx).name.clone(),
            kept: Kept::now(cx),
            _release: release,
        };
        if level != Level::Root {
            this.root_selected = LEVELS.iter().position(|l| *l == level).unwrap_or(0);
            this.enter(level, cx);
        }
        this
    }

    /// Shows a level with its current choice selected.
    pub(in crate::search::ui::quick_switch) fn enter(
        &mut self,
        level: Level,
        cx: &mut Context<Self>,
    ) {
        self.level = level;
        self.selected = match level {
            Level::Root => self.root_selected,
            level => self.chosen_row(level, cx).unwrap_or(0),
        };
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    /// Selects a row; the window shows its choice right away.
    pub(in crate::search::ui::quick_switch) fn select(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let count = self.row_count();
        if count == 0 {
            return;
        }
        self.selected = index.min(count - 1);
        self.scroll.scroll_to_item(self.selected);
        self.show(self.selected, cx);
        cx.notify();
    }

    /// The mouse is over a row: as [`Self::select`] — but a scale moves the rows from under the
    /// mouse, so it is only selected.
    pub(in crate::search::ui::quick_switch) fn hover(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if self.selected == index {
            return;
        }
        match self.level {
            Level::Scale => {
                self.selected = index;
                cx.notify();
            }
            _ => self.select(index, cx),
        }
    }

    pub(in crate::search::ui::quick_switch) fn select_next(
        &mut self,
        _: &SelectNext,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.row_count();
        if count > 0 {
            self.select((self.selected + 1) % count, cx);
        }
    }

    pub(in crate::search::ui::quick_switch) fn select_previous(
        &mut self,
        _: &SelectPrevious,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.row_count();
        if count > 0 {
            self.select((self.selected + count - 1) % count, cx);
        }
    }

    pub(in crate::search::ui::quick_switch) fn confirm(
        &mut self,
        _: &Confirm,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choose(self.selected, cx);
    }

    /// → opens the selected level; on a level of choices it does nothing.
    pub(in crate::search::ui::quick_switch) fn open(
        &mut self,
        _: &Open,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.level == Level::Root {
            self.choose(self.selected, cx);
        }
    }

    /// ← and Backspace go back to the first level; on it they do nothing.
    pub(in crate::search::ui::quick_switch) fn back(
        &mut self,
        _: &Back,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.level != Level::Root {
            self.go_back(cx);
        }
    }

    /// Esc goes back from a level, and closes the popup on the first one.
    pub(in crate::search::ui::quick_switch) fn dismiss(
        &mut self,
        _: &Dismiss,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.level == Level::Root {
            cx.emit(DismissEvent);
        } else {
            self.go_back(cx);
        }
    }

    pub(in crate::search::ui::quick_switch) fn go_back(&mut self, cx: &mut Context<Self>) {
        self.restore(cx);
        self.enter(Level::Root, cx);
    }

    /// Digits pick a row, without modifiers.
    pub(in crate::search::ui::quick_switch) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        if let Some(index) = digit_row(&keystroke.key, self.row_count()) {
            cx.stop_propagation();
            self.selected = index;
            self.choose(index, cx);
        }
    }
}

/// A theme's colors as a row shows them: the frame, the editor, the accent.
fn swatch(ui: &UiColors) -> [gpui::Hsla; 3] {
    let frame = gpui::Hsla { a: 1., ..ui.frame };
    [frame, frame.blend(ui.editor), ui.accent]
}
