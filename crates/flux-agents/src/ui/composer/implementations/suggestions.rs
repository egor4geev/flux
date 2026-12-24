//! The list for `@` (the project's files) and `/` (the agent's commands) over the field.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use flux_search::{PathMatcher, walk_files};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Corner, FontWeight, Window, anchored, deferred, div,
    point, px,
};

use crate::model::composer::{
    FileSearch, Item, Suggestions, Token, command_rows, file_rows, token_at,
};
use crate::ui::composer::Composer;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::file_icon;
use flux_base::motion::Appear;
use flux_base::picker::highlighted_text;
use flux_base::popup;
use flux_base::theme::{self, UiColors};

/// Redraws on nucleo's signals happen at most once per frame (as in ⌘P).
const REFRESH_INTERVAL: Duration = Duration::from_millis(16);

const ROW_HEIGHT: f32 = 32.;
/// The list is as wide as the field, up to this.
const MAX_WIDTH: f32 = 460.;
const PADDING: f32 = 6.;
/// The list's title, its line of keys and the padding.
const CHROME: f32 = 72.;
/// A narrower list says fewer keys.
const ALL_KEYS_WIDTH: f32 = 300.;
/// A longer hint of a command's argument would push its description out.
const HINT_CHARS: usize = 18;

/// The rows in sight, `room` of them at most, the selected one among them: a low window has no
/// place for the whole list above the field.
fn rows_in_sight(count: usize, selected: usize, room: f32) -> std::ops::Range<usize> {
    let fit = ((room / ROW_HEIGHT) as usize).clamp(1, count.max(1));
    let start = (selected + 1).saturating_sub(fit);
    start..(start + fit).min(count)
}

impl Composer {
    pub(in crate::ui::composer) fn update_suggestions(&mut self, cx: &mut Context<Self>) {
        let (text, caret, selection) = {
            let input = self.input.read(cx);
            (input.text(), input.cursor(), input.has_selection())
        };
        // A shell command: no mentions, no slash commands.
        let token = (!selection && !self.shell_mode)
            .then(|| token_at(&text, caret))
            .flatten();
        let Some(token) = token else {
            self.dismissed = None;
            return self.close_suggestions(cx);
        };
        if self.dismissed == Some(token.range().start) {
            return self.close_suggestions(cx);
        }
        self.dismissed = None;
        let same_kind = match (&self.suggestions, &token) {
            (Some(open), Token::Mention { .. }) => matches!(open.token, Token::Mention { .. }),
            (Some(open), Token::Command { .. }) => matches!(open.token, Token::Command { .. }),
            (None, _) => false,
        };
        if !same_kind {
            let files = match token {
                Token::Mention { .. } => Some(self.start_file_search(cx)),
                Token::Command { .. } => None,
            };
            self.suggestions = Some(Suggestions {
                token: token.clone(),
                files,
                selected: 0,
            });
        }
        if let Some(open) = &mut self.suggestions {
            if open.token.query() != token.query() {
                open.selected = 0;
            }
            if let Some(files) = &mut open.files {
                files.matcher.set_query(token.query());
                files.matcher.tick();
            }
            open.token = token;
        }
        self.sync_menu(cx);
        cx.notify();
    }

    fn start_file_search(&mut self, cx: &mut Context<Self>) -> FileSearch {
        let root = self.session.read(cx).model().info.cwd.clone();
        // nucleo calls `notify` from its own threads; the UI task coalesces the signals.
        let (notify, mut signals) = mpsc::unbounded::<()>();
        let matcher = PathMatcher::new(Arc::new(move || {
            notify.unbounded_send(()).ok();
        }));
        let refresh = cx.spawn(async move |this, cx| {
            while signals.next().await.is_some() {
                while signals.try_recv().is_ok() {}
                let refreshed = this.update(cx, |this, cx| {
                    if let Some(files) = this
                        .suggestions
                        .as_mut()
                        .and_then(|open| open.files.as_mut())
                    {
                        files.matcher.tick();
                    }
                    this.sync_menu(cx);
                    cx.notify();
                });
                if refreshed.is_err() {
                    break;
                }
                cx.background_executor().timer(REFRESH_INTERVAL).await;
            }
        });
        let cancel = Arc::new(AtomicBool::new(false));
        let injector = matcher.injector();
        let walk = cx.background_spawn({
            let cancel = cancel.clone();
            async move {
                walk_files(&root, &cancel, |path| injector.push(path));
            }
        });
        FileSearch {
            matcher,
            cancel,
            _tasks: [refresh, walk],
        }
    }

    pub(in crate::ui::composer) fn close_suggestions(&mut self, cx: &mut Context<Self>) {
        if self.suggestions.take().is_some() {
            cx.notify();
        }
        self.sync_menu(cx);
    }

    /// The rows of the open list.
    fn items(&mut self, cx: &App) -> Vec<Item> {
        let Some(open) = &mut self.suggestions else {
            return Vec::new();
        };
        match &open.token {
            Token::Mention { .. } => file_rows(open),
            Token::Command { query, .. } => {
                let model = self.session.read(cx).model();
                command_rows(query, model)
            }
        }
    }

    /// ↑ ↓ ↵ ⇥ Esc go to the list only while it has rows (an empty one lets ↵ send).
    fn sync_menu(&mut self, cx: &mut Context<Self>) {
        let open = !self.items(cx).is_empty();
        self.input
            .update(cx, |input, cx| input.set_menu_open(open, cx));
    }

    pub(in crate::ui::composer) fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.items(cx).len();
        if let Some(open) = &mut self.suggestions
            && count > 0
        {
            open.selected = (open.selected as isize + step).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }

    pub(in crate::ui::composer) fn accept(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.items(cx);
        let (Some(item), Some(open)) = (items.get(index), &self.suggestions) else {
            return;
        };
        let range = open.token.range().clone();
        let replacement = item.replacement();
        self.suggestions = None;
        self.input
            .update(cx, |input, cx| input.replace(range, &replacement, cx));
        self.focus(window, cx);
        self.sync_menu(cx);
        cx.notify();
    }

    pub(in crate::ui::composer) fn dismiss_suggestions(&mut self, cx: &mut Context<Self>) {
        self.dismissed = self
            .suggestions
            .as_ref()
            .map(|open| open.token.range().start);
        self.close_suggestions(cx);
    }
    // --- Drawing ---

    pub(in crate::ui::composer) fn render_list(
        &mut self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let card = self.card_bounds?;
        let open = self.suggestions.as_ref()?;
        let files = matches!(open.token, Token::Mention { .. });
        let searching = open
            .files
            .as_ref()
            .is_some_and(|files| files.matcher.is_running() || files.matcher.item_count() == 0);
        let selected = open.selected;
        let items = self.items(cx);
        let empty = items.is_empty();
        let selected = selected.min(items.len().saturating_sub(1));
        let above = f32::from(card.top()) - popup::POPUP_GAP - popup::WINDOW_MARGIN;
        let in_sight = rows_in_sight(items.len(), selected, above - CHROME);
        let rows: Vec<AnyElement> = items
            .into_iter()
            .enumerate()
            .skip(in_sight.start)
            .take(in_sight.len())
            .map(|(index, item)| {
                suggestion_row(index, index == selected, item, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.accept(index, window, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        let nothing = empty.then(|| {
            let text = match (files, searching) {
                (true, true) => tr("Searching…"),
                (true, false) => tr("No such file in the project"),
                (false, _) => tr("No such command"),
            };
            div()
                .h(px(ROW_HEIGHT))
                .px(px(8.))
                .flex()
                .items_center()
                .text_color(ui.text_muted)
                .child(text)
        });
        let title = if files {
            tr("Mention a file")
        } else {
            tr("Commands and skills")
        };
        let hints: &[(&str, &str)] = &[
            ("↑↓", tr("choose")),
            ("↵", tr("insert")),
            ("Esc", tr("close")),
        ];
        let width = card.size.width.min(px(MAX_WIDTH));
        let hints = match empty {
            true => &hints[2..],
            false if width < px(ALL_KEYS_WIDTH) => &hints[1..],
            false => hints,
        };
        let list = popup::panel(ui)
            .occlude()
            .w(width)
            .p(px(PADDING))
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.dismiss_suggestions(cx)))
            .child(
                div()
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(3.))
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_muted)
                    .child(title),
            )
            .children(rows)
            .children(nothing)
            .child(ui::divider(ui).mx(px(6.)).my(px(4.)))
            .child(
                ui::hint_bar(hints, ui)
                    .px(px(8.))
                    .pb(px(2.))
                    .overflow_hidden()
                    .whitespace_nowrap(),
            );
        // It grows out of the field's corner it hangs over.
        let list = Appear::pop((0., 1.)).apply("claude-suggestions-appear", list);
        Some(
            deferred(
                anchored()
                    .anchor(Corner::BottomLeft)
                    .position(point(card.left(), card.top() - px(popup::POPUP_GAP)))
                    .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
                    .child(list),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

fn suggestion_row(
    index: usize,
    selected: bool,
    item: Item,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let row = div()
        .id(("claude-suggestion", index))
        .h(px(ROW_HEIGHT))
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(9.))
        .rounded(px(ui::RADIUS_POPUP - PADDING))
        .whitespace_nowrap()
        .overflow_hidden()
        .cursor_pointer()
        .when(selected, |row| row.bg(ui.pressed))
        .when(!selected, |row| row.hover(|style| style.bg(ui.hover)));
    match item {
        Item::File { path, positions } => {
            let name_start = path.rfind('/').map_or(0, |slash| slash + 1);
            let name = path[name_start..].to_string();
            let dir = path[..name_start].trim_end_matches('/').to_string();
            let skip = path[..name_start].chars().count();
            let in_name = |position: &usize| position.checked_sub(skip);
            let name_positions: Vec<usize> = positions.iter().filter_map(in_name).collect();
            row.child(file_icon(&name, &ui).render().size(px(15.)))
                .child(div().flex_none().child(highlighted_text(
                    name,
                    &name_positions,
                    ui.match_text,
                )))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(dir),
                )
        }
        Item::Command {
            name,
            hint,
            description,
            positions,
        } => {
            let positions: Vec<usize> = positions.iter().map(|position| position + 1).collect();
            let code = || {
                div()
                    .flex_none()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
            };
            let hint = hint.filter(|hint| hint.chars().count() <= HINT_CHARS);
            row.child(
                code()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(ui::RADIUS_XS))
                    .bg(ui.hover)
                    .child(highlighted_text(
                        format!("/{name}"),
                        &positions,
                        ui.match_text,
                    )),
            )
            .children(hint.map(|hint| code().text_color(ui.dim).child(hint)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(description),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_window_keeps_the_selected_row_in_sight() {
        assert_eq!(rows_in_sight(8, 0, 500.), 0..8);
        assert_eq!(rows_in_sight(8, 0, 130.), 0..4);
        assert_eq!(rows_in_sight(8, 3, 130.), 0..4);
        assert_eq!(rows_in_sight(8, 7, 130.), 4..8);
        // Not even one fits: the selected one is there all the same.
        assert_eq!(rows_in_sight(8, 5, -20.), 5..6);
        assert_eq!(rows_in_sight(0, 0, 130.), 0..0);
    }
}
