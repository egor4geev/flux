use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, HighlightStyle, Stateful, StyledText, Window,
    div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::motion;
use crate::base::picker::highlighted_text;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trn};
use crate::search::model::project_search::{
    Heading, Row, Status, display_text, match_count, split_named, split_path,
};
use crate::search::ui::project_search::ProjectSearch;

/// A list row: the file header and a line with matches have the same height (`uniform_list`).
const ROW_HEIGHT: f32 = 27.;

const ROW_RADIUS: f32 = 7.;

/// The line-number column (the number is right-aligned) and the indent before it: the number sits
/// under the file icon.
const LINE_NUMBER_WIDTH: f32 = 36.;

const LINE_INDENT: f32 = 10.;

/// The width of a file header's chevron: a file found by name keeps its icon in the same column.
const CHEVRON_WIDTH: f32 = 12.;

impl ProjectSearch {
    /// A row of the list; the rows of a file the user just expanded unfold into place.
    pub(in crate::search::ui::project_search) fn render_row(
        &mut self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let unfold = self.disclosure.unfold(index, window);
        let row = self.render_row_content(index, window, cx);
        if unfold < 1. {
            motion::unfold_style(div().w_full().child(row), unfold).into_any_element()
        } else {
            row
        }
    }

    fn render_row_content(
        &mut self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.rows[index] {
            Row::Heading(heading) => self.render_heading(heading, Theme::ui(cx)),
            Row::NamedFile(hit) => self.render_named_file(index, hit, cx),
            Row::MoreFiles => self.render_more_files(index, cx),
            Row::TextNote => self.render_text_note(Theme::ui(cx)),
            Row::File(file) => self.render_file(index, file, window, cx),
            Row::Line { file, line } => self.render_line(index, file, line, cx),
        }
    }

    /// The content of a row that can be picked: the selected one has the selection color, the
    /// others light up under the mouse.
    fn pickable(&self, name: &'static str, index: usize, ui: UiColors) -> Stateful<Div> {
        let selected = self.selected == Some(index);
        div()
            .id((name, index))
            .size_full()
            .px_2()
            .flex()
            .items_center()
            .gap(px(7.))
            .overflow_hidden()
            .rounded(px(ROW_RADIUS))
            .whitespace_nowrap()
            .when(selected, |content| content.bg(ui.list_selected))
            .when(!selected, |content| {
                content.hover(move |style| style.bg(ui.hover))
            })
    }

    fn render_heading(&self, heading: Heading, ui: UiColors) -> AnyElement {
        let (label, count) = match heading {
            Heading::Files => (tr("Files"), Some(self.named.total)),
            Heading::Text => (tr("Text"), None),
        };
        div()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(15.))
            .pb(px(5.))
            .flex()
            .items_end()
            .gap_1p5()
            .child(ui::section_label(label, ui))
            .children(count.map(|count| {
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(count.to_string())
            }))
            .into_any_element()
    }

    /// A file found by name.
    fn render_named_file(&self, index: usize, hit: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = list_row(index);
        let ui = Theme::ui(cx);
        let hit = &self.named.hits[hit];
        let (name, name_positions, dir, dir_positions) = split_named(&hit.path, &hit.positions);
        row.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            this.select_row(index, cx);
            if event.click_count() >= 2 {
                this.open_selected(cx);
            }
        }))
        .child(
            self.pickable("named", index, ui)
                .child(div().flex_none().w(px(CHEVRON_WIDTH)))
                .child(file_icon(&name, &ui).render().size(px(14.)))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .child(highlighted_text(name, &name_positions, ui.match_text)),
                )
                .when(!dir.is_empty(), |content| {
                    content.child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(highlighted_text(dir, &dir_positions, ui.match_text)),
                    )
                }),
        )
        .into_any_element()
    }

    fn render_more_files(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let row = list_row(index);
        let ui = Theme::ui(cx);
        row.cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.expand_named(cx)))
            .child(
                self.pickable("more", index, ui)
                    .child(div().flex_none().w(px(CHEVRON_WIDTH)))
                    .child(icon(IconName::More, ui.dim).size(px(14.)))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(trn(self.named.more(), "{n} more file", "{n} more files")),
                    ),
            )
            .into_any_element()
    }

    /// What stands under «Text» when nothing is there.
    fn render_text_note(&self, ui: UiColors) -> AnyElement {
        let note = match self.status {
            Status::Done(_) => tr("No text matches"),
            _ => tr("Searching…"),
        };
        div()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(15.))
            .flex()
            .items_center()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .child(note)
            .into_any_element()
    }

    /// The header of a file with matches: a click collapses it.
    fn render_file(
        &mut self,
        index: usize,
        file: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = list_row(index);
        let ui = Theme::ui(cx);
        let matches = &self.results[file];
        let collapsed = self.collapsed.contains(&matches.path);
        let (name, dir) = split_path(&matches.path);
        let chevron = self.disclosure.chevron(&matches.path, !collapsed, window);
        row.cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_file(file, cx)))
            .child(
                self.pickable("file", index, ui)
                    .child(crate::base::icons::chevron(chevron, ui.dim).size(px(12.)))
                    .child(file_icon(&name, &ui).render().size(px(14.)))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .child(name),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(dir),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(match_count(matches).to_string()),
                    ),
            )
            .into_any_element()
    }

    /// A line with matches.
    fn render_line(
        &self,
        index: usize,
        file: usize,
        line: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = list_row(index);
        let ui = Theme::ui(cx);
        let selected = self.selected == Some(index);
        let found = &self.results[file].lines[line];
        let (text, ranges) = display_text(found);
        // In the selected row, matches use the color of the current match, as in the
        // preview.
        let style = HighlightStyle {
            background_color: Some(if selected {
                ui.search_match_active
            } else {
                ui.search_match
            }),
            ..Default::default()
        };
        row.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            this.select_row(index, cx);
            if event.click_count() >= 2 {
                this.open_selected(cx);
            }
        }))
        .child(
            self.pickable("line", index, ui)
                .pl(px(LINE_INDENT))
                .gap(px(10.))
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_MD))
                .child(
                    div()
                        .flex_none()
                        .w(px(LINE_NUMBER_WIDTH))
                        .flex()
                        .justify_end()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(if selected { ui.text_muted } else { ui.dim })
                        .child((found.line + 1).to_string()),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_color(ui.foreground)
                        .child(
                            StyledText::new(text)
                                .with_highlights(ranges.into_iter().map(|r| (r, style))),
                        ),
                ),
        )
        .into_any_element()
    }
}

fn list_row(index: usize) -> Stateful<Div> {
    div().id(index).w_full().h(px(ROW_HEIGHT)).px_1p5()
}
