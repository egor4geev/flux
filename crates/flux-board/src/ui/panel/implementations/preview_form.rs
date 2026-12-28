use crate::PreviewTarget;
use crate::ui::panel::{
    BoardCommand, BoardCommandCallback, BoardRenderContext, BoardViewState,
    structs::preview_form::PreviewForm,
};
use flux_base::{
    components as ui, context_menu::Cancel, i18n::tr, icons::IconName, input::TextInput,
};
use gpui::{
    AnyElement, App, EntityId, EntityInputHandler, Focusable, KeyDownEvent, SharedString, Window,
    div, prelude::*, px,
};

impl BoardViewState {
    pub fn edit_preview(
        &mut self,
        current: Option<&PreviewTarget>,
        win: &mut Window,
        cx: &mut App,
    ) {
        self.close_menu();
        let input = cx.new(|cx| {
            let mut field = TextInput::new("localhost:5173", cx);
            if let Some(target) = current {
                field.set_text(&target.address(), cx);
                field.select_all(cx);
            }
            field
        });
        win.focus(&input.focus_handle(cx));
        self.preview_form = Some(PreviewForm {
            input,
            loading: false,
            error: None,
        });
    }

    pub fn close_preview_form(&mut self) -> bool {
        self.preview_form.take().is_some()
    }

    pub fn preview_input(&self) -> Option<EntityId> {
        self.preview_form
            .as_ref()
            .map(|form| form.input.entity_id())
    }

    pub fn preview_request(&mut self, cx: &App) -> Option<(EntityId, PreviewTarget)> {
        let form = self.preview_form.as_mut()?;
        if form.loading {
            return None;
        }
        let Some(target) = PreviewTarget::parse(&form.input.read(cx).text()) else {
            form.error = Some("Enter a loopback address and port");
            return None;
        };
        form.error = None;
        form.loading = true;
        Some((form.input.entity_id(), target))
    }

    /// Revalidate the form after the asynchronous read. An edit cancels the old result.
    pub fn preview_still_requested(
        &mut self,
        token: EntityId,
        target: &PreviewTarget,
        cx: &App,
    ) -> bool {
        let Some(form) = self
            .preview_form
            .as_mut()
            .filter(|f| f.input.entity_id() == token)
        else {
            return false;
        };
        if PreviewTarget::parse(&form.input.read(cx).text()).as_ref() != Some(target) {
            form.loading = false;
            return false;
        }
        form.loading
    }

    pub fn preview_failed(&mut self) {
        if let Some(form) = self.preview_form.as_mut() {
            form.loading = false;
            form.error = Some("Could not load local HTML");
        }
    }
}

impl PreviewForm {
    pub(in crate::ui::panel) fn render(
        &self,
        ctx: &BoardRenderContext,
        cmd: &BoardCommandCallback,
    ) -> AnyElement {
        let ui = ctx.ui;
        let input = self.input.clone();
        let key = cmd.clone();
        let cancel = cmd.clone();
        let submit = cmd.clone();
        let close = cmd.clone();
        let id = |name: &str| SharedString::from(format!("{}-preview-{name}", ctx.scope));
        let field = div()
            .flex_1()
            .min_w_0()
            .child(input.clone())
            .on_action(move |_: &Cancel, win, cx| cancel(BoardCommand::CancelPreview, win, cx))
            .on_key_down(move |event: &KeyDownEvent, win, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let action = match event.keystroke.key.as_str() {
                    "enter" => BoardCommand::ConfirmPreview,
                    "escape" => BoardCommand::CancelPreview,
                    _ => return,
                };
                cx.stop_propagation();
                if !input.update(cx, |field, cx| field.marked_text_range(win, cx).is_some()) {
                    key(action, win, cx);
                }
            });
        let caption = self
            .error
            .map(tr)
            .unwrap_or_else(|| tr("Only this local port, read-only"));
        div()
            .flex()
            .flex_col()
            .py(px(6.))
            .px(px(8.))
            .w_full()
            .min_w_0()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(5.))
                    .child(field)
                    .child(
                        ui::primary_button(
                            id("open"),
                            if self.loading { "…" } else { tr("Open") },
                            !self.loading,
                            ui,
                        )
                        .on_click(move |_, win, cx| submit(BoardCommand::ConfirmPreview, win, cx)),
                    )
                    .child(
                        ui::icon_button(id("close"), IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Cancel"), None))
                            .on_click(move |_, win, cx| {
                                close(BoardCommand::CancelPreview, win, cx)
                            }),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(if self.error.is_some() {
                        ui.error
                    } else {
                        ui.text_muted
                    })
                    .child(caption),
            )
            .into_any_element()
    }
}
