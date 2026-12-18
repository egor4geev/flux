use flux_plugin::api::ui::Tone;
use gpui::prelude::*;
use gpui::{AnyElement, Context, CursorStyle, Div, Focusable, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::trf;
use crate::plugins::ui::settings::{LINES_CONTEXT, Lines, NewLine, PluginSettingsPage};

/// The page's title (the plugin's name) and under it the plugin's description — or, without one,
/// a line about whose settings these are.
pub(in crate::plugins::ui::settings) fn header(
    name: &str,
    description: Option<&str>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_LG))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(name.to_string()),
        )
        .child(div().text_color(ui.text_muted).child(
            description.map(str::to_string).unwrap_or_else(|| {
                trf(
                    "Settings of the plugin “{0}”: it reads them and follows their changes.",
                    &[&name],
                )
                .to_string()
            }),
        ))
}

/// A multi-line field in a box like a text field's: ↵ — a new line; a click on the box's padding
/// puts the caret into it.
///
/// Focused, its border and ring come in as a text field's do (`ui::focus_field`).
pub(in crate::plugins::ui::settings) fn render_lines(
    lines: &Lines,
    window: &Window,
    cx: &mut Context<PluginSettingsPage>,
) -> impl IntoElement + use<> {
    let ui = Theme::ui(cx);
    let focus = lines.input.focus_handle(cx);
    let focused = focus.is_focused(window);
    let input = lines.input.clone();
    // Keyed by the field: a page may have several, in rows without ids.
    let key = lines.input.entity_id().as_u64();
    let field = div()
        .id(("lines", key))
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
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
            window.focus(&focus)
        })
        .on_action(move |_: &NewLine, _, cx| input.update(cx, |input, cx| input.insert("\n", cx)))
        .child(lines.input.clone());
    ui::focus_field(field, ("lines-focus", key), focused, ui)
}

/// The color of a status line's tone, as in the plugins' tool windows.
pub(in crate::plugins::ui::settings) fn tone_color(tone: Tone, ui: UiColors) -> gpui::Hsla {
    match tone {
        Tone::Normal => ui.foreground,
        Tone::Muted => ui.text_muted,
        Tone::Dim => ui.dim,
        Tone::Accent => ui.accent_text,
        Tone::Success => ui.success,
        Tone::Warning => ui.warning,
        Tone::Error => ui.error,
    }
}

/// A pulsing dot: the plugin works ("Checking…"). With the animations off, a still one.
pub(in crate::plugins::ui::settings) fn busy_dot(index: usize, ui: UiColors) -> AnyElement {
    ui::pulse_dot(
        SharedString::from(format!("plugin-setting-busy-{index}")),
        8.,
        ui.accent,
    )
}

/// A field's validation message: fades in, and again when it says something else.
pub(in crate::plugins::ui::settings) fn fading_error(
    error: SharedString,
    ui: UiColors,
) -> AnyElement {
    crate::base::motion::Appear::fade().apply(
        error.clone(),
        div()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.error)
            .child(error),
    )
}
