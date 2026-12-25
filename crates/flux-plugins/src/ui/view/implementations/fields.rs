use gpui::prelude::*;
use gpui::{AnyElement, Context, CursorStyle, ElementId, Entity, Focusable, div, px};

use crate::base::components as ui;
use crate::base::prompt_input::PromptInput;
use crate::base::theme::Theme;
use crate::ui::view::{LINES_CONTEXT, NewLine, PluginView, SubmitField};

impl PluginView {
    /// A multi-line field (API 0.3): a box like a text field's around the growing input; its focus
    /// ring comes in and fades out as a text field's does ([`ui::focus_field`]).
    pub(in crate::ui::view) fn render_lines(
        &self,
        id: &str,
        input: &Entity<PromptInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let focused = self.focused_field.as_deref() == Some(id);
        let (submit, line) = (id.to_string(), id.to_string());
        let focus = input.focus_handle(cx);
        let field = div()
            .id(ElementId::Name(format!("plugin-lines-{id}").into()))
            .key_context(LINES_CONTEXT)
            .w_full()
            .px_2p5()
            .py(px(6.))
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .when(!focused, |field| {
                field.hover(move |style| style.border_color(ui.elevated_border))
            })
            .cursor(CursorStyle::IBeam)
            // A click on the box's padding puts the caret into the field.
            .on_click(move |_, window, _| window.focus(&focus))
            .on_action(
                cx.listener(move |this, _: &SubmitField, _, cx| this.submit_field(&submit, cx)),
            )
            .on_action(cx.listener(move |this, _: &NewLine, _, cx| this.new_line(&line, cx)))
            .child(input.clone());
        let ring = ElementId::Name(format!("plugin-lines-focus-{id}").into());
        ui::focus_field(field, ring, focused, ui).into_any_element()
    }
}
