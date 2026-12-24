//! Drawing the bar: the find row, the Replace row under it, how they slide.

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, Render,
    SharedString, Stateful, Window, div, px,
};

use crate::ui::find_bar::{
    Counter, DeployReplace, Dismiss, FindBar, FocusNextField, ReplaceAll, ReplaceNext,
    SelectAllMatches, SelectNextMatch, SelectPreviousMatch, ToggleCaseSensitive, ToggleRegex,
    ToggleWholeWord,
};
use flux_base::components::{self as ui, GAP, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::input::TextInput;
use flux_base::motion;
use flux_base::theme::{self, Theme, UiColors};

/// The fields are this wide while the bar has the room, and no narrower than that.
const FIELD_WIDTH: f32 = 420.;

const FIELD_MIN_WIDTH: f32 = 130.;

const FIELD_HEIGHT: f32 = 30.;

/// The chevron's button and the gap after it: what the fields stand to the right of.
const CHEVRON_WIDTH: f32 = 24.;

const ROW_GAP: f32 = 4.;

/// The counter keeps the arrows in place as the numbers change.
const COUNTER_MIN_WIDTH: f32 = 88.;

/// What the counter takes of a narrow row at most; a longer reason of an invalid expression ends in "…".
const COUNTER_MAX_WIDTH: f32 = 170.;

/// The search library's words before the reason: the mark and the color say it is an error.
const REGEX_ERROR: &str = "regex parse error: ";

/// The counter's text, and all of it for the tooltip where it is an expression's error.
fn error_text(message: SharedString) -> (SharedString, Option<SharedString>) {
    match message.strip_prefix(REGEX_ERROR) {
        Some(reason) => (reason.to_string().into(), Some(message)),
        None => (message, None),
    }
}

/// The input of a field: the field draws its frame.
pub(in crate::ui::find_bar) fn find_field(
    placeholder: &'static str,
    icon: IconName,
    cx: &mut Context<TextInput>,
) -> TextInput {
    TextInput::new(placeholder, cx)
        .code()
        .icon(icon)
        .borderless()
}

/// A tooltip with the keys the command has while the focus is in the field: they are right when it
/// is in the text, too.
fn tip(
    label: &'static str,
    action: &dyn Action,
    focus: &FocusHandle,
    window: &Window,
    cx: &App,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static + use<> {
    ui::tooltip(label, ui::shortcut_in(action, focus, window, cx))
}

/// A field with its input and what stands in it at the right.
fn field(input: &Entity<TextInput>, inside: Option<Div>, window: &Window, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let focused = input.focus_handle(cx).is_focused(window);
    div()
        .flex_shrink()
        .flex_basis(px(FIELD_WIDTH))
        .min_w(px(FIELD_MIN_WIDTH))
        .h(px(FIELD_HEIGHT))
        .pl(px(9.))
        .pr(px(3.))
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(if focused { ui.accent } else { ui.input_border })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(input.clone()),
        )
        .children(inside)
}

fn row() -> Div {
    div().w_full().flex().items_center().gap(px(ROW_GAP))
}

impl FindBar {
    /// The query with its options in the field, the counter, the arrows, "select all", ×.
    fn find_row(&self, chevron: f32, window: &Window, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let focus = self.query.focus_handle(cx);
        let tip = |label, action: &dyn Action| tip(label, action, &focus, window, cx);
        let counter = match self.counter(cx) {
            Counter::None => None,
            Counter::Found(label) => Some((label, None, ui.text_muted, None)),
            Counter::Error(message) => {
                let (label, whole) = error_text(message);
                Some((label, Some(IconName::Warning), ui.error, whole))
            }
        };
        row()
            .child(
                chevron_button("toggle-replace", chevron, ui)
                    .tooltip(tip(tr("Toggle Replace"), &DeployReplace))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_replace(window, cx)
                    })),
            )
            .child(field(
                &self.query,
                Some(self.options(window, cx)),
                window,
                cx,
            ))
            .child(
                div()
                    .flex_none()
                    .min_w(px(COUNTER_MIN_WIDTH))
                    .max_w(px(COUNTER_MAX_WIDTH))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .gap_1()
                    .children(counter.map(|(label, mark, color, whole)| {
                        div()
                            .id("counter")
                            .when_some(whole, |counter, whole| {
                                counter.tooltip(ui::tooltip(whole, None))
                            })
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_color(color)
                            .children(mark.map(|mark| icon(mark, color).size(px(13.)).flex_none()))
                            .child(div().min_w_0().truncate().child(label))
                    })),
            )
            .child(
                ui::icon_button("previous", IconName::ArrowUp, ui)
                    .tooltip(tip(tr("Previous Match"), &SelectPreviousMatch))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.step(true, cx))),
            )
            .child(
                ui::icon_button("next", IconName::ArrowDown, ui)
                    .tooltip(tip(tr("Next Match"), &SelectNextMatch))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.step(false, cx))),
            )
            .child(
                ui::icon_button("select-all", IconName::CheckAll, ui)
                    .tooltip(tip(tr("Select All Matches"), &SelectAllMatches))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.select_all_matches(window, cx)
                    })),
            )
            .child(div().flex_1())
            .child(
                ui::icon_button("close", IconName::Close, ui)
                    .tooltip(tip(tr("Close"), &Dismiss))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                    ),
            )
    }

    /// Match Case, Whole Word, Regular Expression: inside the query's field.
    fn options(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let focus = self.query.focus_handle(cx);
        let tip = |label, action: &dyn Action| tip(label, action, &focus, window, cx);
        let option = |id, icon, on| ui::toggle_button(id, icon, on, ui).size(px(24.));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_0p5()
            .child(
                option("case", IconName::CaseSensitive, self.case_sensitive)
                    .tooltip(tip(tr("Match Case"), &ToggleCaseSensitive))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.case_sensitive, cx)
                    })),
            )
            .child(
                option("word", IconName::WholeWord, self.whole_word)
                    .tooltip(tip(tr("Whole Word"), &ToggleWholeWord))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.whole_word, cx)
                    })),
            )
            .child(
                option("regex", IconName::Regex, self.regex)
                    .tooltip(tip(tr("Regular Expression"), &ToggleRegex))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.toggle_option(|this| &mut this.regex, cx)
                    })),
            )
    }

    /// The replacement under the query (nothing under the chevron), and what to do with it.
    fn replace_row(&self, window: &Window, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let focus = self.replacement.focus_handle(cx);
        let tip = |label, action: &dyn Action| tip(label, action, &focus, window, cx);
        row()
            .pl(px(CHEVRON_WIDTH + ROW_GAP))
            .child(field(&self.replacement, None, window, cx).key_context("ReplaceField"))
            .child(
                ui::text_button("replace", tr("Replace"), false, ui)
                    .tooltip(tip(tr("Replace"), &ReplaceNext))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.replace_next(cx))),
            )
            .child(
                ui::text_button("replace-all", tr("Replace All"), false, ui)
                    .tooltip(tip(tr("Replace All"), &ReplaceAll))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.replace_all(cx))),
            )
    }

    /// The Replace row as much as it has unfolded, `None` folded.
    fn unfolding_replace_row(&self, window: &mut Window, cx: &Context<Self>) -> Option<AnyElement> {
        let (replace_t, replace_shown) = self.replace_revealed();
        let replace_row =
            (self.replace_open || replace_shown > 0.).then(|| self.replace_row(window, cx));
        // Unfolding or folding, the row shows within a clip that grows from nothing (the gap above
        // it included), so the text below moves with it instead of jumping a row; folded, it takes
        // no input.
        replace_row.map(|replace_row| {
            if replace_t >= 1. {
                return replace_row.into_any_element();
            }
            window.request_animation_frame();
            let height = self.replace_height.clone();
            let gap = 0.375 * f32::from(window.rem_size());
            let unfolding = div()
                .relative()
                .flex_none()
                .pt(px(gap))
                .child(replace_row)
                .child(
                    gpui::canvas(
                        move |bounds, window, _| {
                            let measured = f32::from(bounds.size.height);
                            if height.replace(measured) != measured {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .opacity(replace_shown.clamp(0., 1.));
            let clip = div()
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .overflow_hidden()
                .mt(px(-gap))
                .h(px(self.replace_height.get() * replace_shown))
                .child(unfolding);
            if self.replace_open {
                clip.into_any_element()
            } else {
                motion::inert(clip).into_any_element()
            }
        })
    }
}

impl Render for FindBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let find_row = self.find_row(self.replace_revealed().1, window, cx);
        let replace_row = self.unfolding_replace_row(window, cx);
        let bar =
            div()
                .key_context("FindBar")
                .relative()
                .flex_none()
                .flex()
                .flex_col()
                .gap_1p5()
                .px(px(10.))
                .py(px(6.))
                .font_family(theme::ui_font())
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.foreground)
                .on_action(cx.listener(|this, _: &SelectNextMatch, _, cx| this.step(false, cx)))
                .on_action(cx.listener(|this, _: &SelectPreviousMatch, _, cx| this.step(true, cx)))
                .on_action(cx.listener(|this, _: &SelectAllMatches, window, cx| {
                    this.select_all_matches(window, cx)
                }))
                .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
                .on_action(cx.listener(|this, _: &FocusNextField, window, cx| {
                    this.focus_next_field(window, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleCaseSensitive, _, cx| {
                    this.toggle_option(|this| &mut this.case_sensitive, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleWholeWord, _, cx| {
                    this.toggle_option(|this| &mut this.whole_word, cx)
                }))
                .on_action(cx.listener(|this, _: &ToggleRegex, _, cx| {
                    this.toggle_option(|this| &mut this.regex, cx)
                }))
                .on_action(cx.listener(|this, _: &ReplaceNext, _, cx| this.replace_next(cx)))
                .on_action(cx.listener(|this, _: &ReplaceAll, _, cx| this.replace_all(cx)))
                .child(find_row)
                .children(replace_row)
                // The divider under the bar runs from edge to edge of the island, inset from the
                // rounded corners.
                .child(
                    div()
                        .absolute()
                        .left(px(GAP))
                        .right(px(GAP))
                        .bottom_0()
                        .h(px(1.))
                        .bg(ui.divider),
                )
                // Its height, for the slide (the first slide starts from the frame that measured it).
                .child({
                    let height = self.height.clone();
                    gpui::canvas(
                        move |bounds, window, _| {
                            let measured = f32::from(bounds.size.height);
                            if height.replace(measured) != measured {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full()
                });
        // Sliding down from under the tabs: the room it takes grows, the bar comes down within it,
        // fading in over the first half; closing, it slides back up. At rest, it lays out as is.
        let (t, shown) = self.revealed();
        if t >= 1. {
            return bar.into_any_element();
        }
        window.request_animation_frame();
        let height = self.height.get();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .h(px(height * shown))
            .child(
                bar.opacity((shown / 0.5).clamp(0., 1.))
                    .transform_translate(px(0.), px(-height * (1. - shown))),
            )
            .into_any_element()
    }
}

/// [`ui::icon_button`] with a chevron that turns as the Replace row unfolds (`openness`, 0 → 1:
/// pointing right → down).
fn chevron_button(id: &'static str, openness: f32, colors: UiColors) -> Stateful<Div> {
    // The same group as `ui::icon_button`'s: the icon lights up under the mouse.
    const GROUP: &str = "icon-button";
    div()
        .id(id)
        .group(GROUP)
        .flex_none()
        .size(px(CHEVRON_WIDTH))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .active(move |style| motion::press(style.bg(colors.pressed)))
        .hover(move |style| style.bg(colors.hover))
        .child(
            flux_base::icons::chevron(openness, colors.text_muted)
                .size(px(15.))
                .id("icon")
                .group_hover(GROUP, move |style| style.text_color(colors.foreground)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expressions_error_is_said_by_its_reason() {
        let (label, whole) = error_text("regex parse error: unclosed group".into());
        assert_eq!(label.as_ref(), "unclosed group");
        assert_eq!(whole, Some("regex parse error: unclosed group".into()));
        assert_eq!(error_text("No results".into()), ("No results".into(), None));
    }
}
