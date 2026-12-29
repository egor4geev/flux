use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, DismissEvent, MouseButton, SharedString, Window, div, px,
    uniform_list,
};

use crate::model::console::short_when;
use crate::model::history::{HistoryRow, SessionAge, seconds, shown_prompt};
use crate::ui::history::SessionsPopup;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::picker::{self, picker_heading};
use flux_base::theme::{self, Theme, UiColors};
use flux_base::{agent_registry, keymap};

/// The popup's own key context: ⌘⌫ deletes the selected session (in the filter too — the binding
/// comes after the field's own ⌘⌫). The list's keys are the picker's.
const CONTEXT: &str = "Picker ClaudeHistory";
const WIDTH: f32 = 372.;
/// Rows in sight at most: the rest scrolls.
const VISIBLE_ROWS: f32 = 13.;
/// The room for the list while there is nothing in it.
const EMPTY_HEIGHT: f32 = 132.;
const ROW_GROUP: &str = "history-row";
/// A prompt in a tooltip, in characters.
const PROMPT_CHARS: usize = 160;

impl Render for SessionsPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The rest of the window: the filter, the switch and the header above the popup.
        let room = f32::from(window.viewport_size().height) - 220.;
        ui::popover(ui)
            .key_context(CONTEXT)
            .w(px(WIDTH))
            .flex()
            .flex_col()
            // A press between the rows keeps the popup: the keyboard stays in the filter.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation()
            })
            .on_action(
                cx.listener(|this, _: &picker::SelectNext, _, cx| this.step(true, false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &picker::SelectPrevious, _, cx| this.step(false, false, cx)),
            )
            .on_action(
                cx.listener(|this, _: &picker::SelectNextPage, _, cx| this.step(true, true, cx)),
            )
            .on_action(
                cx.listener(|this, _: &picker::SelectPreviousPage, _, cx| {
                    this.step(false, true, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &picker::SelectFirst, _, cx| this.select_end(false, cx)),
            )
            .on_action(cx.listener(|this, _: &picker::SelectLast, _, cx| this.select_end(true, cx)))
            .on_action(cx.listener(|this, _: &picker::Confirm, window, cx| {
                this.open_row(this.selected, window, cx)
            }))
            .on_action(cx.listener(|this, _: &picker::DeleteSelected, window, cx| {
                this.delete(this.selected, window, cx)
            }))
            .on_action(cx.listener(|_, _: &picker::Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(div().p(px(6.)).child(self.filter.clone()))
            .child(self.render_list(room, ui, cx))
            .child(ui::divider(ui))
            .child(self.render_archive_switch(ui, cx))
    }
}

impl SessionsPopup {
    fn render_list(&self, room: f32, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        if self.rows.is_empty() {
            return self.render_empty(ui);
        }
        let row = ui::metrics(cx).row;
        let height = (row * VISIBLE_ROWS)
            .min(room)
            .max(3. * row)
            .min(row * self.rows.len() as f32);
        uniform_list(
            "agent-sessions",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                range
                    .map(|index| this.render_row(index, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .h(px(height))
        .mb(px(6.))
        .into_any_element()
    }

    fn render_empty(&self, ui: UiColors) -> AnyElement {
        let empty = div()
            .h(px(EMPTY_HEIGHT))
            .px(px(16.))
            .flex()
            .flex_col()
            .justify_center();
        match &self.sessions {
            None => empty
                .gap(px(18.))
                .children([210., 260., 170.].map(|width| ui::skeleton(width, ui))),
            Some(sessions) if sessions.is_empty() => {
                empty.child(ui::empty_state(IconName::Chat, tr("No sessions"), "", ui))
            }
            Some(_) => empty.child(ui::empty_state(
                IconName::Search,
                tr("Nothing found"),
                "",
                ui,
            )),
        }
        .into_any_element()
    }

    fn render_archive_switch(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("sessions-show-archived")
            .m(px(5.))
            .px(px(9.))
            .h(px(ui::metrics(cx).row + 4.))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .text_color(ui.text_soft)
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_archived(cx)))
            .child(tr("Show archived"))
            .child(ui::switch(
                "sessions-archived-switch",
                self.show_archived,
                ui,
            ))
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let height = px(ui::metrics(cx).row);
        if let Some(HistoryRow::Heading(age)) = self.rows.get(index) {
            return div()
                .w_full()
                .h(height)
                .px(px(15.))
                .child(picker_heading(age_label(*age), ui))
                .into_any_element();
        }
        let Some(session) = self.session(index) else {
            return div().h(height).into_any_element();
        };
        let selected = index == self.selected;
        let open = self.open.contains(&session.id);
        let archived = self.store.read(cx).is_archived(&session.id);
        let glyph = agent_registry::descriptor(session.agent_id.as_str(), cx)
            .map(|agent| flux_base::icons::agent_brand_icon(&agent, 14., ui).into_any_element())
            .unwrap_or_else(|| {
                icon(IconName::Agents, ui.text_muted)
                    .size(px(14.))
                    .into_any_element()
            });
        let title_color = if archived {
            ui.text_muted
        } else {
            ui.foreground
        };
        let time = short_when(self.now, seconds(session.modified));
        let row = div()
            .id(("agent-session", index))
            .group(ROW_GROUP)
            .relative()
            .size_full()
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
            .when_some(session_details(session), |row, details| {
                row.tooltip(ui::tooltip(details, None))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.selected = index;
                this.open_row(index, window, cx)
            }))
            .child(
                div()
                    .flex_none()
                    .when(archived, |glyph| glyph.opacity(0.6))
                    .child(glyph),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(title_color)
                    .child(flux_base::markdown::plain_title(&session.title)),
            )
            .children(open.then(|| ui::badge(tr("already open"), ui.accent_text)))
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .when(selected, |time| time.invisible())
                    .group_hover(ROW_GROUP, |time| time.invisible())
                    .child(time),
            )
            .child(self.render_actions(index, selected, archived, ui, cx));
        div()
            .w_full()
            .h(height)
            .px(px(6.))
            .child(row)
            .into_any_element()
    }

    /// The archive and the trash, in the time's place on the row pointed at or selected.
    fn render_actions(
        &self,
        index: usize,
        selected: bool,
        archived: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (glyph, label) = if archived {
            (IconName::Rollback, tr("Restore from the Archive"))
        } else {
            (IconName::Archive, tr("Archive"))
        };
        let delete_keys = keymap::shortcut("picker::DeleteSelected", "cmd-backspace");
        div()
            .absolute()
            .right(px(5.))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .when(!selected, |actions| {
                actions
                    .invisible()
                    .group_hover(ROW_GROUP, |actions| actions.visible())
            })
            .child(
                ui::icon_button(("history-archive", index), glyph, ui)
                    .size(px(22.))
                    .tooltip(ui::tooltip(label, None))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.archive_row(index, cx)
                    })),
            )
            .child(
                ui::icon_button(("history-delete", index), IconName::Trash, ui)
                    .size(px(22.))
                    .tooltip(ui::tooltip(tr("Delete Session"), Some(delete_keys.into())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.delete(index, window, cx)
                    })),
            )
    }
}

fn age_label(age: SessionAge) -> &'static str {
    match age {
        SessionAge::Recent => tr("Recent"),
        SessionAge::Yesterday => tr("Yesterday"),
        SessionAge::Week => tr("This Week"),
        SessionAge::Earlier => tr("Earlier"),
    }
}

/// What the row has no room for: the first prompt and the branch.
fn session_details(session: &flux_agent::SavedSession) -> Option<SharedString> {
    let prompt = shown_prompt(session).map(|prompt| crate::shorten(&prompt, PROMPT_CHARS));
    let parts: Vec<String> = prompt.into_iter().chain(session.branch.clone()).collect();
    (!parts.is_empty()).then(|| parts.join("\n").into())
}
