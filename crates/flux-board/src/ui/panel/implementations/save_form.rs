use gpui::prelude::*;
use gpui::{
    AnyElement, App, EntityInputHandler, Focusable, Hsla, KeyDownEvent, PathBuilder, SharedString,
    Window, canvas, div, point, px,
};

use crate::api::BoardHostEvent;
use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext, SaveForm};
use flux_base::components as ui;
use flux_base::context_menu::Cancel;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::input::{InputEvent, TextInput};
use flux_base::motion;

const TITLE_LIMIT: usize = 60;

impl SaveForm {
    pub(in crate::ui::panel) fn new(
        board_id: String,
        title: &str,
        saved: Option<&(String, bool)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let (name, shared) =
            saved.map_or((title, false), |(name, shared)| (name.as_str(), *shared));
        let input = cx.new(|cx| {
            let mut field = TextInput::new(tr("Board title"), cx);
            field.set_text(limited_title(name), cx);
            field.select_all(cx);
            field
        });
        cx.subscribe(&input, |input, _: &InputEvent, cx| {
            let text = input.read(cx).text();
            let limited = limited_title(&text);
            if limited != text {
                input.update(cx, |field, cx| field.set_text(limited, cx));
            }
        })
        .detach();
        let previous_focus = window.focused(cx).map(|handle| handle.downgrade());
        window.focus(&input.focus_handle(cx));
        Self {
            board_id,
            input,
            shared,
            previous_focus,
        }
    }

    pub(in crate::ui::panel) fn set_scope(&mut self, shared: bool, window: &mut Window, cx: &App) {
        self.shared = shared;
        window.focus(&self.input.focus_handle(cx));
    }

    pub(in crate::ui::panel) fn restore_focus(&self, window: &mut Window, cx: &App) {
        if self.input.focus_handle(cx).is_focused(window)
            && let Some(previous) = self.previous_focus.as_ref().and_then(|f| f.upgrade())
        {
            window.focus(&previous);
        }
    }

    pub(in crate::ui::panel) fn request(self, original: &str, cx: &App) -> BoardHostEvent {
        save_request(
            self.board_id,
            &self.input.read(cx).text(),
            original,
            self.shared,
        )
    }

    pub(in crate::ui::panel) fn render(
        &self,
        width: f32,
        ctx: &BoardRenderContext,
        on_cmd: &BoardCommandCallback,
    ) -> AnyElement {
        let ui = ctx.ui;
        let compact = width < 450.;
        let stacked = width < 260.;
        let input = self.input.clone();
        let on_key = on_cmd.clone();
        let on_cancel = on_cmd.clone();
        let shared = self.shared;
        let name = div()
            .flex_1()
            .min_w_0()
            .child(input.clone())
            .on_action(move |_: &Cancel, window, cx| {
                on_cancel(BoardCommand::CancelSave, window, cx);
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let cmd = match event.keystroke.key.as_str() {
                    "enter" => BoardCommand::ConfirmSave,
                    "escape" => BoardCommand::CancelSave,
                    "tab" => BoardCommand::SetSaveScope(!shared),
                    _ => return,
                };
                cx.stop_propagation();
                let composing = input.update(cx, |field, cx| {
                    field.marked_text_range(window, cx).is_some()
                });
                if !composing {
                    on_key(cmd, window, cx);
                }
            });
        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(if compact { 4. } else { 9. }))
            .child(scope_picker(shared, compact, ctx, on_cmd))
            .child(confirm_button(width < 340., ctx, on_cmd))
            .child(
                ui::icon_button(
                    SharedString::from(format!("{}-cancel-save", ctx.scope)),
                    IconName::Close,
                    ui,
                )
                .tooltip(ui::tooltip(tr("Cancel"), None))
                .on_click({
                    let on_cmd = on_cmd.clone();
                    move |_, window, cx| on_cmd(BoardCommand::CancelSave, window, cx)
                }),
            );
        div()
            .flex_none()
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .px(px(if compact { 6. } else { 10. }))
            .gap(px(if compact { 5. } else { 9. }))
            .border_b_1()
            .border_color(ui.divider)
            .when(!stacked, |row| row.h(px(41.)))
            .when(stacked, |row| row.flex_col().py(px(6.)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .gap(px(9.))
                    .when(stacked, |el| el.w_full())
                    .when(!stacked, |el| el.flex_1())
                    .when(!compact, |el| el.child(bookmark(false, ui.accent_text)))
                    .child(name),
            )
            .child(controls)
            .into_any_element()
    }
}

fn limited_title(text: &str) -> &str {
    text.char_indices()
        .nth(TITLE_LIMIT)
        .map_or(text, |(end, _)| &text[..end])
}

fn save_request(board_id: String, text: &str, original: &str, shared: bool) -> BoardHostEvent {
    let title = text.trim();
    BoardHostEvent::SaveRequested {
        board_id,
        title: if title.is_empty() { original } else { title }.to_owned(),
        shared,
    }
}

fn scope_picker(
    shared: bool,
    compact: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    div()
        .flex_none()
        .flex()
        .gap(px(1.))
        .p(px(2.))
        .rounded(px(9.))
        .bg(ui.hover)
        .children([false, true].map(|all| {
            let label = match (compact, all) {
                (false, false) => tr("This project"),
                (false, true) => tr("Every project"),
                (true, false) => tr("Project"),
                (true, true) => tr("All"),
            };
            let tip = if all {
                tr("All projects")
            } else {
                tr("This project only")
            };
            let selected = shared == all;
            let color = if selected {
                ui.foreground
            } else {
                ui.text_muted
            };
            let on_cmd = on_cmd.clone();
            div()
                .id(SharedString::from(format!(
                    "{}-save-scope-{all}",
                    ctx.scope
                )))
                .flex_none()
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .text_size(px(12.5))
                .text_color(color)
                .whitespace_nowrap()
                .cursor_pointer()
                .border_1()
                .border_color(gpui::transparent_black())
                .when(selected, |el| {
                    el.bg(ui.elevated).border_color(ui.island_border)
                })
                .when(!selected, |el| {
                    el.hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                })
                .active(motion::press)
                .tooltip(ui::tooltip(tip, None))
                .on_click(move |_, window, cx| on_cmd(BoardCommand::SetSaveScope(all), window, cx))
                .px(px(if compact { 4. } else { 9. }))
                .child(label)
        }))
        .into_any_element()
}

fn confirm_button(
    tiny: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_cmd = on_cmd.clone();
    let id = SharedString::from(format!("{}-confirm-save", ctx.scope));
    let button = if tiny {
        ui::primary_button(id, "", true, ui)
            .w(px(ui::ICON_BUTTON_SIZE))
            .px_0()
            .justify_center()
            .child(icon(IconName::Check, ui.label_on(ui.accent)).size(px(15.)))
            .tooltip(ui::tooltip(tr("Save"), None))
    } else {
        ui::primary_button(id, tr("Save"), true, ui)
    };
    button
        .on_click(move |_, window, cx| on_cmd(BoardCommand::ConfirmSave, window, cx))
        .into_any_element()
}

/// The shared icon set has no bookmark. Use the same silhouette for outline and filled states.
pub(in crate::ui::panel) fn bookmark(filled: bool, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let p = |x, y| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let mut path = if filled {
                PathBuilder::fill()
            } else {
                PathBuilder::stroke(px(1.4))
            };
            path.move_to(p(3., 14.));
            path.line_to(p(3., 3.));
            path.curve_to(p(5., 1.), p(3., 1.));
            path.line_to(p(10., 1.));
            path.curve_to(p(12., 3.), p(12., 1.));
            path.line_to(p(12., 14.));
            path.line_to(p(7.5, 11.));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(15.))
    .flex_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_request_trims_the_name_and_keeps_scope_and_board_identity() {
        let request = save_request("release".into(), "  План / Май 🗓  ", "Original", true);
        assert_eq!(
            request,
            BoardHostEvent::SaveRequested {
                board_id: "release".into(),
                title: "План / Май 🗓".into(),
                shared: true,
            }
        );
        let empty = save_request("site".into(), "  ", "Страница", false);
        assert_eq!(
            empty,
            BoardHostEvent::SaveRequested {
                board_id: "site".into(),
                title: "Страница".into(),
                shared: false,
            }
        );
    }

    #[test]
    fn title_limit_counts_characters_across_non_ascii_text() {
        let title = format!("{}💬", "я".repeat(59));
        assert_eq!(limited_title(&title), title);
        assert_eq!(limited_title(&format!("{title}ещё")), title);
    }
}
