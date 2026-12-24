//! Around the texts: the window's title, the file and how many blocks wait, what the panes are, the buttons under them.

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, Window, div, px,
};

use crate::model::merge::{Pane, Progress, Side};
use crate::ui::merge::structs::columns::Columns;
use crate::ui::merge::{
    ApplyResult, MergeView, NextConflict, PreviousConflict, ResolveSimpleConflicts, State,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::theme::{Theme, UiColors};

const HEADER: f32 = 44.;

const TOOLBAR: f32 = 38.;

const CAPTIONS: f32 = 29.;

const INSET: f32 = 14.;

/// In a window narrower than this "Resolve Simple" is its icon alone.
const NARROW: f32 = 760.;

/// How many blocks wait, and the color of its dot.
fn status(progress: Progress, ui: &UiColors) -> (String, gpui::Hsla) {
    match progress {
        Progress::Conflicts(count) => {
            (trn(count, "{n} conflict", "{n} conflicts"), ui.diff_deleted)
        }
        Progress::Changes(count) => (
            trn(
                count,
                "{n} change without a decision",
                "{n} changes without a decision",
            ),
            ui.warning,
        ),
        Progress::Done => (tr("Everything is resolved").to_string(), ui.success),
    }
}

impl MergeView {
    fn keys(
        &self,
        action: &dyn Action,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<SharedString> {
        ui::shortcut_in(action, &self.focus_handle, window, cx)
    }

    /// The file's folder, from the root of its repository.
    fn folder(&self) -> String {
        let folder = self
            .relative
            .as_deref()
            .and_then(|path| path.rsplit_once('/'));
        folder
            .map(|(folder, _)| folder.to_string())
            .unwrap_or_default()
    }

    /// "Merge" and the ✕.
    pub(in crate::ui::merge) fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .h(px(HEADER))
            .pl(px(16.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Merge, ui.text_soft).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Merging")),
            )
            .child(
                ui::icon_button("merge-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                    ),
            )
    }

    /// The file, how many blocks wait, the way around them.
    pub(in crate::ui::merge) fn render_toolbar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let name = self.title();
        div()
            .flex_none()
            .h(px(TOOLBAR))
            .pl(px(INSET))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(13.))
            .child(file_icon(&name, &ui).render().flex_none().size(px(14.)))
            .child(
                div()
                    .flex_shrink()
                    .min_w(px(40.))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .child(self.folder()),
            )
            .children(self.render_steps(window, cx))
    }

    /// The status, the way around the blocks and "Resolve Simple".
    fn render_steps(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let State::Ready(panes) = &self.state else {
            return Vec::new();
        };
        let ui = Theme::ui(cx);
        let (text, color) = status(panes.model.progress(), &ui);
        let some = !panes.model.blocks.is_empty();
        let go = |id: &'static str, glyph, tip, forward: bool| {
            ui::icon_button(id, glyph, ui)
                .tooltip(tip)
                .when(!some, |button| button.opacity(0.4))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.step(forward, cx)))
                .into_any_element()
        };
        let up = ui::tooltip(
            tr("Previous Change"),
            self.keys(&PreviousConflict, window, cx),
        );
        let down = ui::tooltip(tr("Next Change"), self.keys(&NextConflict, window, cx));
        let status = div()
            .flex_none()
            .mr(px(4.))
            .flex()
            .items_center()
            .gap(px(7.))
            .text_size(px(12.))
            .text_color(ui.text_muted)
            .child(div().flex_none().size(px(7.)).rounded_full().bg(color))
            .child(text);
        let mut steps = vec![
            status.into_any_element(),
            go("merge-previous", IconName::ArrowUp, up, false),
            go("merge-next", IconName::ArrowDown, down, true),
        ];
        steps.push(self.render_simple(window, cx));
        steps
    }

    fn render_simple(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let some = self.has_simple();
        let label = tr("Resolve Simple");
        let narrow = f32::from(window.viewport_size().width) < NARROW + 200.;
        let tip = tr("Take the changes of one side and merge the conflicts of different words");
        let button = div()
            .id("merge-simple")
            .flex_none()
            .h(px(26.))
            .ml(px(4.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .text_size(px(12.))
            .child(icon(IconName::Sparkle, ui.text_soft).size(px(14.)))
            .when(!narrow, |button| button.child(label))
            .tooltip(ui::tooltip(
                tip,
                self.keys(&ResolveSimpleConflicts, window, cx),
            ));
        match some {
            false => button.opacity(0.4),
            true => button
                .cursor_pointer()
                .hover(move |button| button.bg(ui.hover))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.resolve_simple(cx))),
        }
        .into_any_element()
    }

    /// "Yours main | Result | Theirs feature/x", each over its text.
    pub(in crate::ui::merge) fn render_captions(
        &self,
        width: f32,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let State::Ready(panes) = &self.state else {
            return None;
        };
        let ui = Theme::ui(cx);
        let columns = Columns::new(width);
        let caption = |pane: Pane| {
            let (label, name) = match pane.side() {
                Some(side) => panes.captions[side as usize].clone(),
                None => (tr("Result"), String::new()),
            };
            let (left, width) = columns.of(pane);
            div()
                .absolute()
                .left(px(left))
                .top_0()
                .w(px(width))
                .h_full()
                .pl(px(INSET))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.text_soft)
                        .child(label),
                )
                .child(div().min_w_0().truncate().child(name))
        };
        let row = div()
            .relative()
            .flex_none()
            .h(px(CAPTIONS))
            .overflow_hidden()
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(12.))
            .text_color(ui.text_muted)
            .children(Pane::ALL.map(caption));
        Some(row)
    }

    /// Instead of the texts: why there is nothing to merge, or what can be taken.
    pub(in crate::ui::merge) fn render_note(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let area = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(px(13.))
            .text_color(ui.text_muted);
        let (glyph, color, text) = match &self.state {
            State::OneSided(text) => (IconName::Warning, ui.warning, text.clone()),
            State::Note(text) => (IconName::Info, ui.dim, text.clone()),
            State::Loading | State::Ready(_) => return area.into_any_element(),
        };
        area.child(icon(glyph, color).size(px(14.)))
            .child(text)
            .into_any_element()
    }

    pub(in crate::ui::merge) fn render_footer(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let ready = matches!(self.state, State::Ready(_)) && !self.finishing;
        let whole = matches!(self.state, State::OneSided(_)) && !self.finishing;
        let accept = |id: &'static str, label: &'static str, side: Side| {
            ui::text_button(id, label, false, ui)
                .when(!ready && !whole, |button| button.opacity(0.4))
                .when(ready || whole, |button| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        match &this.state {
                            State::Ready(_) => this.take_all(side, cx),
                            _ => this.accept(side, window, cx),
                        }
                    }))
                })
        };
        let left = accept("merge-accept-left", tr("Accept Left Side"), Side::Left);
        let right = accept("merge-accept-right", tr("Accept Right Side"), Side::Right);
        let apply_keys = self.keys(&ApplyResult, window, cx);
        div()
            .flex_none()
            .px(px(16.))
            .py(px(11.))
            .flex()
            .items_center()
            .gap(px(9.))
            .border_t_1()
            .border_color(ui.divider)
            .child(left)
            .child(right)
            .child(div().flex_1())
            .child(
                ui::text_button("merge-cancel", tr("Discard"), false, ui).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx)),
                ),
            )
            .when(!whole, |footer| {
                footer.child(
                    ui::primary_button("merge-apply", tr("Apply"), ready, ui)
                        .tooltip(ui::tooltip(tr("Apply"), apply_keys))
                        .when(ready, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.apply(window, cx)
                            }))
                        }),
                )
            })
    }
}
