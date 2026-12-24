use std::{cell::Cell, path::Path, rc::Rc, time::Duration};

use flux_agent::session::{ShellEntry, ShellState, TurnSummary, UserEntry};
use flux_agent::{Entry, EntryId, EntryKind, Notice, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClipboardItem, FontWeight, Hsla, InteractiveText,
    SharedString, StyledImage, StyledText, TextRun, Window, div, font, img, px,
};
use serde_json::Value;

use crate::chat::AgentChatEvent;
use crate::model::transcript::{
    AttachmentBlock, FoldKey, Mention, Segment, clip_chars, clip_lines, command_output,
    edge_mentions, first_line, format_duration, format_elapsed, format_tokens, is_step,
    leading_attachments, preview_dimensions, split_mentions, stopped, turn_cost, turn_label,
};
use crate::services::transcript::existing_image_file;
use crate::ui::selection::{self, Collect};
use crate::ui::transcript::{
    DecodedThumb, PictureJob, REVEALED_FADE, REVEALED_HOLD, Redraw, Renderer, attachment_preview,
    bang_badge, callout_box, chevron, code_box, copy_icon, message_status, note, note_copied,
    notice_row, pulse, separator, small_button, small_button_frame, state_mark, turn_mark,
};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::markdown::{self, Marks};
use flux_base::motion::{self, Appear};
use flux_base::region_guard;
use flux_base::theme::{self, UiColors};
use flux_editor::api::Location;

/// The user's bubbles and command cards take at most this share of the column.
const BUBBLE_SHARE: f32 = 0.78;

/// A row of Claude's actions.
pub(in crate::ui::transcript) const ROW_HEIGHT: f32 = 26.;

/// Where a tool's details start: under the row's label, past the icon.
const DETAIL_INSET: f32 = 22.;

/// Output lines shown before "Show more".
pub(in crate::ui::transcript) const CLIP_LINES: usize = 12;

/// The cards' corners.
pub(in crate::ui::transcript) const CARD_RADIUS: f32 = 10.;

/// Maximum device-pixel edge for inline chat previews: [`TOOL_PREVIEW_MAX_W`] at 2× Retina.
const TOOL_THUMB_MAX_SIDE: u32 = 2 * TOOL_PREVIEW_MAX_W as u32;

/// Maximum device-pixel edge for compact user-message thumbnails.
const USER_THUMB_MAX_SIDE: u32 = 256;

/// Maximum logical width and height for `ToolCall::ImageGeneration` inline previews.
const GEN_PREVIEW_MAX_W: f32 = 520.;

const GEN_PREVIEW_MAX_H: f32 = 360.;

/// Maximum logical width and height for generic `ToolResult.images` previews (e.g. MCP media).
pub(in crate::ui::transcript) const TOOL_PREVIEW_MAX_W: f32 = 220.;

pub(in crate::ui::transcript) const TOOL_PREVIEW_MAX_H: f32 = 180.;

impl Renderer<'_> {
    /// The thumbnail `index` of entry `id`, noted as drawn now; asked for when not decoded
    /// (`start_pictures`).
    fn thumbnail(
        &self,
        id: EntryId,
        index: usize,
        image: &flux_agent::ImageAttachment,
        max_side: u32,
    ) -> Option<&DecodedThumb> {
        let key = (id, index);
        self.state
            .thumb_drawn
            .borrow_mut()
            .insert(key, self.state.frame.get());
        let thumb = self.state.images.get(&key);
        if matches!(thumb, None | Some(DecodedThumb::Released { .. })) && !image.data.is_empty() {
            self.state
                .wanted
                .borrow_mut()
                .entry(key)
                .or_insert_with(|| PictureJob {
                    key,
                    media_type: image.media_type.clone(),
                    data: image.data.clone(),
                    max_side,
                });
        }
        thumb
    }

    /// Something in the item moves: it is drawn again as `redraw` says.
    pub(in crate::ui::transcript) fn animating(&self, redraw: Redraw) {
        self.redraw.set(self.redraw.get().max(redraw));
    }

    /// The item of `entry`, appearing while the entry has just arrived: the user's message rises
    /// from the field below, growing out of its corner by the field (`BOUNCE`); the "Done" card
    /// pops (`POP`); Claude's other blocks fade in rising a little (`SMOOTH`, on the tick).
    pub(in crate::ui::transcript) fn arrival(&self, entry: &Entry, body: AnyElement) -> AnyElement {
        let (appear, curve, redraw) = match &entry.kind {
            EntryKind::User(_) | EntryKind::Shell(_) => (
                Appear::slide(0., 16.).scale(0.96).origin(1., 1.),
                motion::BOUNCE,
                Redraw::Frame,
            ),
            EntryKind::TurnEnd(_) if !self.model.turn_changes(entry.id).is_empty() => (
                Appear::pop((0.5, 1.)).scale(0.95),
                motion::POP,
                Redraw::Frame,
            ),
            _ => (
                Appear::slide(0., 8.).curve(motion::SMOOTH),
                motion::SMOOTH,
                Redraw::Tick,
            ),
        };
        match self.state.arriving(entry.id, curve) {
            Some(since) => {
                self.animating(redraw);
                appear
                    .style(div().child(body), motion::progress(since, curve))
                    .into_any_element()
            }
            None => body,
        }
    }

    /// A step that joined an open group fades in, rising a little — not the group's first, which
    /// came with the group.
    pub(in crate::ui::transcript) fn arriving_step(
        &self,
        entry: &Entry,
        row: AnyElement,
    ) -> AnyElement {
        match self.state.arriving(entry.id, motion::SMOOTH) {
            Some(since) => {
                self.animating(Redraw::Tick);
                Appear::slide(0., 6.)
                    .style(div().child(row), motion::progress(since, motion::SMOOTH))
                    .into_any_element()
            }
            None => row,
        }
    }

    /// The body of a row, a card or a group that opens and closes (`open` now): shown while open;
    /// for a moment after it flips, it unfolds — its clip glides from nothing to the body's height
    /// (`SMOOTH`) as it fades in — or folds away, taking no input.
    pub(in crate::ui::transcript) fn fold(
        &self,
        id: EntryId,
        open: bool,
        body: Option<AnyElement>,
    ) -> Option<AnyElement> {
        self.fold_body(FoldKey::Entry(id), open, body)
    }

    pub(in crate::ui::transcript) fn fold_body(
        &self,
        id: FoldKey,
        open: bool,
        body: Option<AnyElement>,
    ) -> Option<AnyElement> {
        let Some(fold) = self.state.folding(id, open) else {
            return body.filter(|_| open);
        };
        let body = body?;
        self.animating(fold.redraw);
        let shown = fold.shown();
        let heights = self.state.fold_heights.clone();
        let natural = heights.borrow().get(&id).copied();
        let opacity = if open { (shown / 0.6).min(1.) } else { shown };
        let clip = div()
            .overflow_hidden()
            .opacity(opacity.clamp(0., 1.))
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    heights.borrow_mut().insert(id, bounds.size.height);
                }
            });
        // The first frame measures the body: hidden when it opens, whole when it folds.
        let clip = match natural {
            Some(height) => clip.h(height * shown.max(0.)),
            None if open => clip.h(px(0.)),
            None => clip,
        };
        let clip = clip.child(body);
        Some(if open {
            clip.into_any_element()
        } else {
            motion::inert(clip).into_any_element()
        })
    }

    /// A top-level entry on its side of the conversation.
    pub(in crate::ui::transcript) fn top_entry(&self, entry: &Entry, lead: bool) -> AnyElement {
        match &entry.kind {
            EntryKind::User(user) => self.user(entry.id, user),
            EntryKind::Shell(shell) => self.shell(entry.id, shell),
            EntryKind::Notice(notice @ Notice::Compacted { .. }) => self.notice(entry.id, notice),
            _ => self.claude(lead, self.entry(entry, 0)),
        }
    }

    /// The search's marks for the texts of the entry `id` (none while nothing is searched).
    pub(in crate::ui::transcript) fn marks(&self, id: EntryId) -> Option<Rc<Marks>> {
        let search = self
            .state
            .search
            .as_ref()
            .filter(|search| !search.needle.is_empty())?;
        let mut marks = self.marks.borrow_mut();
        let marks = marks.entry(id).or_insert_with(|| {
            Rc::new(Marks {
                needle: search.needle.clone(),
                active: search
                    .current
                    .filter(|(entry, _)| *entry == id)
                    .map(|(_, index)| index),
                count: Cell::new(0),
                color: self.ui.search_match,
                active_color: self.ui.search_match_active,
            })
        });
        Some(marks.clone())
    }

    /// What makes the texts of the entry `id` selectable with the mouse (`selection`).
    pub(in crate::ui::transcript) fn select(&self, id: EntryId) -> Collect {
        Collect::new(
            id,
            self.state.frame.get(),
            self.state.selection.as_ref(),
            self.ui.selection,
            self.state.drawn.clone(),
        )
    }

    /// A line of text with the search's matches in it marked.
    pub(in crate::ui::transcript) fn marked(&self, id: EntryId, text: String) -> AnyElement {
        match self.marks(id) {
            Some(marks) => {
                let highlights = marks.highlights(&text);
                if highlights.is_empty() {
                    text.into_any_element()
                } else {
                    StyledText::new(text)
                        .with_highlights(highlights)
                        .into_any_element()
                }
            }
            None => text.into_any_element(),
        }
    }

    pub(in crate::ui::transcript) fn entry(&self, entry: &Entry, depth: usize) -> AnyElement {
        match &entry.kind {
            EntryKind::User(user) => self.user(entry.id, user),
            EntryKind::Text { text, streaming } => self.text(entry.id, text, *streaming),
            _ if is_step(&entry.kind) => self.steps(entry),
            EntryKind::Thinking { .. } => div().into_any_element(),
            EntryKind::Tool(tool) => self.tool_entry(entry.id, tool, depth),
            EntryKind::Notice(notice) => self.notice(entry.id, notice),
            EntryKind::TurnEnd(summary) => self.turn_end(entry.id, summary),
            EntryKind::Shell(shell) => self.shell(entry.id, shell),
        }
    }

    /// A tool call that isn't a minor step: a card for a command, an edit, a subagent; a row with
    /// its details for the rest (a question, the plan).
    fn tool_entry(&self, id: EntryId, tool: &ToolEntry, depth: usize) -> AnyElement {
        let element = match &tool.call {
            ToolCall::Edit { .. } | ToolCall::Write { .. } | ToolCall::NotebookEdit { .. } => {
                self.edit_card(id, tool)
            }
            ToolCall::ImageGeneration { .. } => self.image_generation_card(id, tool),
            ToolCall::Subagent { .. } if depth == 0 => self.agent_card(id, tool),
            ToolCall::ExitPlanMode { .. } => self.plan(id, tool),
            ToolCall::AskUserQuestion { .. } => self.questions(id, tool),
            _ => self.tool(id, tool),
        };
        match self.state.highlighted(id) {
            Some(elapsed) => self.highlight(id, element, elapsed),
            None => element,
        }
    }

    /// An entry a click brought into sight: an accent frame over it, which fades after a moment.
    pub(in crate::ui::transcript) fn highlight(
        &self,
        id: EntryId,
        element: AnyElement,
        elapsed: Duration,
    ) -> AnyElement {
        let ui = self.ui;
        let frame = div()
            .absolute()
            .top(px(-3.))
            .bottom(px(-3.))
            .left(px(-3.))
            .right(px(-3.))
            .rounded(px(CARD_RADIUS + 3.))
            .border_2()
            .border_color(UiColors::tint(ui.accent, 0.85))
            .bg(UiColors::tint(ui.accent, 0.07));
        let frame = if elapsed < REVEALED_HOLD {
            frame.into_any_element()
        } else {
            frame
                .with_animation(
                    ("claude-revealed", id),
                    Animation::new(REVEALED_FADE),
                    |frame, delta| frame.opacity(1. - delta),
                )
                .into_any_element()
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .child(element)
            .child(frame)
            .into_any_element()
    }

    // --- The user's side ---

    /// The user's message: a plugin's attachments, mentions at its ends and pictures as chips
    /// above a bubble on the right, the time (or Queued, Cancelled) under it, Copy / Edit and
    /// resend / Rewind the code on hover.
    fn user(&self, id: EntryId, user: &UserEntry) -> AnyElement {
        if let Some(sender) = &user.sender {
            return self.mail(id, user, sender);
        }
        let ui = self.ui;
        let (attachments, text) = leading_attachments(&user.text);
        let (chips, text) = edge_mentions(text);
        let thumbnails: Vec<AnyElement> = user
            .images
            .iter()
            .enumerate()
            .filter_map(|(index, image)| {
                if image.data.is_empty() {
                    return None;
                }
                let content: AnyElement =
                    match self.thumbnail(id, index, image, USER_THUMB_MAX_SIDE) {
                        Some(DecodedThumb::Ready { image, .. }) => {
                            img(gpui::ImageSource::Render(image.clone()))
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover)
                                .into_any_element()
                        }
                        Some(DecodedThumb::Failed) => return None,
                        _ => div()
                            .size_full()
                            .bg(UiColors::tint(ui.foreground, 0.06))
                            .into_any_element(),
                    };
                let chat = self.chat.clone();
                Some(
                    div()
                        .id(("claude-user-image", (id as usize) * 16 + index))
                        .w(px(64.))
                        .h(px(48.))
                        .rounded(px(RADIUS_SM))
                        .overflow_hidden()
                        .border_1()
                        .border_color(UiColors::tint(ui.foreground, 0.14))
                        .cursor_pointer()
                        .hover(move |style| style.border_color(ui.accent))
                        .tooltip(ui::tooltip(tr("Preview"), None))
                        .child(content)
                        .on_click(move |_, _, cx| {
                            // The popup takes the focus: nothing under the thumbnail may take it.
                            cx.stop_propagation();
                            chat.update(cx, |chat, cx| chat.preview_images(id, index, cx))
                                .ok();
                        })
                        .into_any_element(),
                )
            })
            .collect();
        let chips: Vec<AnyElement> = attachments
            .into_iter()
            .enumerate()
            .map(|(index, block)| self.attachment_chip(id, index, block))
            .chain(
                chips
                    .into_iter()
                    .enumerate()
                    .map(|(index, chip)| self.mention_chip(id, index, chip)),
            )
            .collect();
        let above = (!chips.is_empty() || !thumbnails.is_empty()).then(|| {
            div()
                .max_w(gpui::relative(BUBBLE_SHARE))
                .flex()
                .flex_wrap()
                .justify_end()
                .items_end()
                .gap_1p5()
                .children(chips)
                .children(thumbnails)
        });
        let status = message_status(user);
        let bubble = (!text.trim().is_empty()).then(|| {
            div()
                .max_w(gpui::relative(BUBBLE_SHARE))
                .px(px(14.))
                .pt(px(8.))
                .pb(px(9.))
                .rounded(px(12.))
                .bg(UiColors::tint(ui.foreground, 0.06))
                .cursor_text()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    selection::mouse_down(self.chat.clone(), id),
                )
                .child(self.user_text(id, text, user.cancelled))
        });
        let cancel = user
            .uuid
            .clone()
            .filter(|_| user.queued)
            .map(|uuid: String| {
                let session = self.session.clone();
                small_button(("claude-cancel-queued", id), IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Don't Send"), None))
                    .on_click(move |_, _, cx| {
                        session.update(cx, |session, cx| session.cancel_queued(&uuid, cx))
                    })
            });
        let group: SharedString = format!("claude-user-{id}").into();
        let actions = (!user.queued && !user.cancelled).then(|| {
            let prompt = !user.text.trim_start().starts_with('/');
            let copied = self.state.just_copied(id);
            let chat = self.chat.clone();
            let copy = small_button_frame(("claude-user-copy", id), ui)
                .child(copy_icon(copied, 13., ui.text_muted, ui.text_muted))
                .tooltip(ui::tooltip(tr("Copy"), None))
                .on_click(move |_, _, cx| {
                    chat.update(cx, |chat, cx| {
                        chat.copy_message(id, cx);
                        note_copied(chat, id, cx);
                    })
                    .ok();
                });
            let edit = prompt.then(|| {
                let chat = self.chat.clone();
                small_button(("claude-user-edit", id), IconName::Pencil, ui)
                    .tooltip(ui::tooltip(tr("Edit and Resend"), None))
                    .on_click(move |_, window, cx| {
                        chat.update(cx, |chat, cx| chat.edit_message(id, window, cx))
                            .ok();
                    })
            });
            let rewind = prompt.then(|| {
                let chat = self.chat.clone();
                small_button(("claude-user-rewind", id), IconName::Rollback, ui)
                    .tooltip(ui::tooltip(tr("Rewind Code to Before This Message"), None))
                    .on_click(move |_, window, cx| {
                        chat.update(cx, |chat, cx| chat.rewind_code(id, window, cx))
                            .ok();
                    })
            });
            // They fade in under the pointer (an id keeps the fade).
            div()
                .id(("claude-user-actions", id))
                .flex()
                .items_center()
                .gap(px(2.))
                .when(!copied, |row| {
                    row.opacity(0.)
                        .group_hover(group.clone(), |style| style.opacity(1.))
                })
                .child(copy)
                .children(edit)
                .children(rewind)
        });
        let footer = div()
            .h(px(20.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.dim)
            .children(actions)
            .when(user.queued, |row| {
                row.child(icon(IconName::Clock, ui.dim).size(px(12.)))
            })
            .children(status)
            .children(cancel);
        div()
            .group(group.clone())
            .flex()
            .flex_col()
            .items_end()
            .gap(px(5.))
            .when(user.queued || user.cancelled, |column| column.opacity(0.65))
            .children(above)
            .children(bubble)
            .child(footer)
            .into_any_element()
    }

    /// A mention at an end of the message, as a chip: the file's icon, its name and lines; a
    /// click opens it there.
    fn mention_chip(&self, id: EntryId, index: usize, chip: Mention<'_>) -> AnyElement {
        let ui = self.ui;
        let name = Path::new(chip.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(chip.path)
            .to_string();
        let label = match chip.lines {
            Some((first, last)) if first == last => format!("{name}:{first}"),
            Some((first, last)) => format!("{name}:{first}–{last}"),
            None => name.clone(),
        };
        let location = Location {
            path: self.root.join(chip.path),
            line: chip.lines.map_or(0, |(first, _)| first.saturating_sub(1)),
            start: 0,
            end: 0,
        };
        let chat = self.chat.clone();
        let file = file_icon(&name, &ui);
        div()
            .id(("claude-mention-chip", (id as usize) * 16 + index))
            .h(px(22.))
            .px(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(RADIUS_SM))
            .bg(UiColors::tint(ui.foreground, 0.06))
            .border_1()
            .border_color(UiColors::tint(ui.foreground, 0.08))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .cursor_pointer()
            .hover(move |style| style.border_color(ui.accent))
            .tooltip(ui::tooltip(
                chip.raw.trim_start_matches('@').to_string(),
                None,
            ))
            .child(file.render().size(px(13.)))
            .child(label)
            .on_click(move |_, _, cx| {
                let location = location.clone();
                chat.update(cx, |_, cx| cx.emit(AgentChatEvent::OpenLocation(location)))
                    .ok();
            })
            .into_any_element()
    }

    /// What a plugin's session sent with the message (part 10.3: a task — its key, text, comments):
    /// a chip with its label, the text on hover.
    fn attachment_chip(&self, id: EntryId, index: usize, block: AttachmentBlock<'_>) -> AnyElement {
        let ui = self.ui;
        let preview = attachment_preview(block.text);
        div()
            .id(("claude-attachment-chip", (id as usize) * 16 + index))
            .h(px(22.))
            .px(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(RADIUS_SM))
            .bg(UiColors::tint(ui.foreground, 0.06))
            .border_1()
            .border_color(UiColors::tint(ui.foreground, 0.08))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .when(!preview.is_empty(), |chip| {
                chip.tooltip(ui::tooltip(preview, None))
            })
            .child(icon(IconName::Paperclip, ui.text_muted).size(px(13.)))
            .child(block.label.to_string())
            .into_any_element()
    }

    /// The message's text; file mentions (`@src/a.rs#L3-9`) look like links and open the file.
    pub(in crate::ui::transcript) fn user_text(
        &self,
        id: EntryId,
        text: &str,
        cancelled: bool,
    ) -> AnyElement {
        let ui = self.ui;
        let segments = split_mentions(text);
        let mut display = String::new();
        let mut runs = Vec::new();
        let mut ranges = Vec::new();
        let mut targets = Vec::new();
        let base = TextRun {
            len: 0,
            font: font(theme::UI_FONT),
            color: ui.foreground,
            background_color: None,
            underline: None,
            strikethrough: cancelled.then(|| gpui::StrikethroughStyle {
                thickness: px(1.),
                color: Some(ui.dim),
            }),
        };
        for segment in &segments {
            match segment {
                Segment::Text(text) => {
                    runs.push(TextRun {
                        len: text.len(),
                        ..base.clone()
                    });
                    display.push_str(text);
                }
                Segment::Mention { raw, path, lines } => {
                    let start = display.len();
                    display.push_str(raw);
                    runs.push(TextRun {
                        len: raw.len(),
                        font: font(theme::code_font()),
                        color: ui.accent_text,
                        background_color: Some(UiColors::tint(ui.accent, 0.14)),
                        ..base.clone()
                    });
                    ranges.push(start..display.len());
                    targets.push(Location {
                        path: self.root.join(path),
                        line: lines.map_or(0, |(first, _)| first.saturating_sub(1)),
                        start: 0,
                        end: 0,
                    });
                }
            }
        }
        let runs = match self.marks(id) {
            Some(marks) => marks.mark(&display, runs),
            None => runs,
        };
        let links = message_links(&display, &ranges);
        let link_ranges: Vec<_> = links.iter().map(|(range, _)| range.clone()).collect();
        let runs = flux_base::links::link_runs(runs, &link_ranges, ui.accent_text);
        let select = self.select(id);
        let (index, runs) = select.text(&display, runs, selection::Joint::Block, None);
        let styled = StyledText::new(display).with_runs(runs);
        let layout = styled.layout().clone();
        // The bubble takes the mouse (`user`).
        let selectable = |text: AnyElement| select.wrap(index, &layout, text);
        if ranges.is_empty() && links.is_empty() {
            return selectable(styled.into_any_element());
        }
        let chat = self.chat.clone();
        let mentions = ranges.len();
        let links = Rc::new(links);
        let clicked = links.clone();
        let text = InteractiveText::new(("claude-user-text", id), styled)
            .on_click(
                ranges.into_iter().chain(link_ranges).collect(),
                move |index, window, cx| {
                    if let Some(location) = targets.get(index).cloned() {
                        chat.update(cx, |_, cx| cx.emit(AgentChatEvent::OpenLocation(location)))
                            .ok();
                    } else {
                        match clicked.get(index - mentions) {
                            Some((_, flux_base::links::Target::Plugin(link))) => {
                                let store = flux_base::links::store_of(window, cx);
                                flux_base::links::activate(link, store, cx);
                            }
                            Some((_, flux_base::links::Target::Url(url))) => {
                                flux_base::links::open_url(url, cx)
                            }
                            None => {}
                        }
                    }
                },
            )
            .tooltip(move |index, window, cx| {
                let (_, target) = links.iter().find(|(range, _)| range.contains(&index))?;
                match target {
                    flux_base::links::Target::Plugin(link) => {
                        let store = flux_base::links::store_of(window, cx);
                        flux_base::links::tooltip_view(link, store, cx)
                    }
                    flux_base::links::Target::Url(url) => {
                        Some(flux_base::links::url_tooltip(url, cx))
                    }
                }
            })
            .into_any_element();
        selectable(text)
    }

    /// A `!` command: a terminal card on the user's side — the command, how it ended (or a clock
    /// and Stop while it runs), its output; under it, whether Claude got the output.
    fn shell(&self, id: EntryId, shell: &ShellEntry) -> AnyElement {
        let ui = self.ui;
        let running = shell.state == ShellState::Running;
        let output = shell.output.trim_end();
        let expandable = !output.is_empty();
        let expanded = expandable && self.state.expanded(id, true);
        let status: Option<AnyElement> = match shell.state {
            ShellState::Running => {
                let chat = self.chat.clone();
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .children(shell.started.map(|started| {
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(format_elapsed(started.elapsed()))
                        }))
                        .child(
                            ui::text_button(("claude-shell-stop", id), tr("Stop"), true, ui)
                                .h(px(22.))
                                .on_click(move |_, _, cx| {
                                    chat.update(cx, |chat, cx| chat.stop_shell(id, cx)).ok();
                                }),
                        )
                        .into_any_element(),
                )
            }
            ShellState::Done => {
                let mut parts = Vec::new();
                if let Some(code) = shell.exit_code {
                    parts.push(trf("exit {0}", &[&code]));
                }
                if let Some(duration) = shell.duration {
                    parts.push(format_duration(duration));
                }
                let failed = shell.exit_code.is_some_and(|code| code != 0);
                (!parts.is_empty()).then(|| {
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(if failed { ui.error } else { ui.dim })
                        .child(parts.join(" · "))
                        .into_any_element()
                })
            }
            ShellState::Stopped => state_mark(ToolState::Interrupted, ui),
            ShellState::Failed => Some(ui::badge(tr("failed"), ui.error).into_any_element()),
        };
        let header = div()
            .id(("claude-shell", id))
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(CARD_RADIUS - 1.))
            .child(bang_badge(ui))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(12.))
                    .text_color(ui.foreground)
                    .child(self.marked(id, first_line(&shell.command))),
            )
            .when(running, |row| {
                row.child(pulse(("claude-shell-pulse", id), ui))
            })
            .children(status)
            .when(expandable, |row| {
                row.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .child(chevron(expanded, ui))
                    .on_click(self.toggle(id, expanded))
            });
        let folding = expandable && self.state.folding(FoldKey::Entry(id), false).is_some();
        let body = (expanded || folding).then(|| {
            let color = if shell.state == ShellState::Failed {
                ui.error
            } else {
                ui.text_muted
            };
            div()
                .border_t_1()
                .border_color(ui.divider)
                .px(px(10.))
                .py(px(8.))
                .child(self.marked_output_lines(id, output, color))
                .into_any_element()
        });
        let body = self.fold(id, expanded, body);
        let note = if shell.delivered {
            tr("Claude got the output")
        } else {
            tr("Claude will get the output")
        };
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(5.))
            .child(
                div()
                    .w(gpui::relative(BUBBLE_SHARE))
                    .flex()
                    .flex_col()
                    .rounded(px(CARD_RADIUS))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.editor)
                    .child(header)
                    .children(body),
            )
            .child(
                div()
                    .h(px(16.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(note),
            )
            .into_any_element()
    }

    // --- Claude's text and thinking ---

    fn text(&self, id: EntryId, text: &str, streaming: bool) -> AnyElement {
        let ui = self.ui;
        let Some(parsed) = self.state.texts.get(&id) else {
            return div().child(text.to_string()).into_any_element();
        };
        let group: SharedString = format!("claude-text-{id}").into();
        let copied = self.state.just_copied(id);
        let copy = (!streaming).then(|| self.copy_button(id, text.to_string()));
        // The copy button sits over the message's bottom right corner: no room is taken for it.
        let select = self.select(id);
        div()
            .group(group.clone())
            .relative()
            .cursor_text()
            .on_mouse_down(
                gpui::MouseButton::Left,
                selection::mouse_down(self.chat.clone(), id),
            )
            .child(markdown::render_selectable(
                &parsed.blocks,
                ui.foreground,
                self.theme,
                format!("claude-code-{id}"),
                self.marks(id).as_deref(),
                &select,
            ))
            .children(copy.map(|copy| {
                div()
                    .id(("claude-text-copy", id))
                    .absolute()
                    .right(px(-4.))
                    .bottom(px(-4.))
                    .rounded(px(ui::RADIUS_XS))
                    .bg(ui.island)
                    .when(!copied, |corner| {
                        corner
                            .opacity(0.)
                            .group_hover(group.clone(), |style| style.opacity(1.))
                    })
                    .child(copy)
            }))
            .into_any_element()
    }

    /// A small copy button (its entry shows it while the pointer is over it; the check mark stays
    /// a moment after a click).
    fn copy_button(&self, id: EntryId, text: String) -> AnyElement {
        let ui = self.ui;
        let copied = self.state.just_copied(id);
        let chat = self.chat.clone();
        div()
            .id(("claude-copy", id))
            .size(px(20.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ui::RADIUS_XS))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(tr("Copy"), None))
            .child(copy_icon(copied, 13., ui.dim, ui.success))
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                chat.update(cx, |chat, cx| note_copied(chat, id, cx)).ok();
            })
            .into_any_element()
    }

    // --- Claude's steps ---

    /// The flip of an entry's expansion (`expanded` now), for a click handler.
    pub(in crate::ui::transcript) fn toggle(
        &self,
        id: EntryId,
        expanded: bool,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let chat = self.chat.clone();
        move |_, _, cx| {
            chat.update(cx, |chat, cx| {
                chat.shown_transcript_mut().toggle(id, expanded);
                cx.notify();
            })
            .ok();
        }
    }

    /// One plate, a row per statement behind a prompt mark: the steps read as one call.
    fn command_script(&self, id: EntryId, steps: &[&str]) -> AnyElement {
        let ui = self.ui;
        code_box("", ui.foreground, ui)
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(steps.iter().map(|step| {
                div()
                    .flex()
                    .gap(px(6.))
                    .child(div().flex_none().text_color(ui.dim).child("$"))
                    .child(div().min_w_0().child(self.marked(id, (*step).to_string())))
            }))
            .into_any_element()
    }

    /// What the tool returned, as images and/or text (clipped); `None` — nothing.
    pub(in crate::ui::transcript) fn result_body(
        &self,
        id: EntryId,
        tool: &ToolEntry,
    ) -> Option<AnyElement> {
        let result = tool.result.as_ref()?;
        let images = self.tool_images_strip(id, tool, TOOL_PREVIEW_MAX_W, TOOL_PREVIEW_MAX_H, true);
        let text = result.text.trim_end();
        let text_el = if text.trim().is_empty() {
            None
        } else if tool.state == ToolState::Denied {
            // A refusal is the user's (or a rule's) words: prose, not output.
            Some(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(self.ui.text_muted)
                    .child(clip_chars(text.trim_start_matches("Error: "), 600))
                    .into_any_element(),
            )
        } else {
            let color = if result.is_error {
                self.ui.error
            } else {
                self.ui.text_muted
            };
            Some(self.output_lines(id, text, color))
        };
        match (images, text_el) {
            (Some(strip), Some(text_el)) => Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(strip)
                    .child(text_el)
                    .into_any_element(),
            ),
            (Some(strip), None) => Some(strip),
            (None, Some(text_el)) => Some(text_el),
            (None, None) => None,
        }
    }

    pub(in crate::ui::transcript) fn command_body(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        command: &str,
        steps: Option<&[&str]>,
    ) -> Option<AnyElement> {
        let ui = self.ui;
        let (stdout, stderr, interrupted) = command_output(tool);
        let long_command = command.contains('\n') || command.len() > 60;
        if steps.is_none()
            && !long_command
            && stdout.trim().is_empty()
            && stderr.trim().is_empty()
            && !interrupted
        {
            return self.result_body(id, tool);
        }
        let script = match steps {
            Some(steps) => Some(self.command_script(id, steps)),
            None if long_command => Some(
                code_box("", ui.text_muted, ui)
                    .child(self.marked(id, command.to_string()))
                    .into_any_element(),
            ),
            None => None,
        };
        Some(self.command_content(id, script, (stdout, stderr, interrupted)))
    }

    fn command_content(
        &self,
        id: EntryId,
        script: Option<AnyElement>,
        (stdout, stderr, interrupted): (&str, &str, bool),
    ) -> AnyElement {
        let ui = self.ui;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .children(script)
            .when(!stdout.trim().is_empty(), |column| {
                column.child(self.marked_output_lines(id, stdout.trim_end(), ui.foreground))
            })
            .when(!stderr.trim().is_empty(), |column| {
                column.child(self.marked_output_lines(id, stderr.trim_end(), ui.warning))
            })
            .when(interrupted, |column| {
                column.child(note(tr("The command was interrupted"), ui.warning))
            })
            .into_any_element()
    }

    /// Generated image, its file actions, and a disclosure for the generation prompt.
    fn image_generation_card(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        let ToolCall::ImageGeneration {
            revised_prompt,
            saved_path,
            ..
        } = &tool.call
        else {
            return self.tool(id, tool);
        };
        let existing_file = existing_image_file(saved_path);
        let image_count = tool.result.as_ref().map_or(0, |result| result.images.len());
        let running = matches!(tool.state, ToolState::Streaming | ToolState::Running);
        let card = div()
            .id(("claude-img-gen", id))
            .w_full()
            .max_w(px(GEN_PREVIEW_MAX_W + 24.))
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .bg(UiColors::tint(ui.foreground, 0.03))
            .p_3()
            .flex()
            .flex_col()
            .gap_2();
        if running {
            return card
                .min_h(px(132.))
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("Generating image…"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(pulse(("claude-img-gen-pulse", id), ui))
                        .child(format_elapsed(tool.started.elapsed())),
                )
                .into_any_element();
        }

        let chat = self.chat.clone();
        let open = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            chat.update(cx, |chat, cx| chat.open_tool_image(id, 0, cx))
                .ok();
        };
        let preview = self
            .tool_images_strip(id, tool, GEN_PREVIEW_MAX_W, GEN_PREVIEW_MAX_H, false)
            .or_else(|| {
                existing_file.as_ref().map(|path| {
                    div()
                        .id(("claude-img-disk-open", id))
                        .w_full()
                        .h(px(GEN_PREVIEW_MAX_H))
                        .overflow_hidden()
                        .rounded(px(RADIUS_MD))
                        .cursor_pointer()
                        .child(
                            img(path.clone())
                                .size_full()
                                .object_fit(gpui::ObjectFit::Contain),
                        )
                        .on_click(open.clone())
                        .into_any_element()
                })
            });
        let chat_save = self.chat.clone();
        let actions = (image_count > 0 || existing_file.is_some()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(
                    ui::text_button(("claude-img-open", id), tr("Open in Tab"), false, ui)
                        .on_click(open),
                )
                .child(
                    ui::text_button(("claude-img-save", id), tr("Save a copy…"), false, ui)
                        .on_click(move |_, window, cx| {
                            chat_save
                                .update(cx, |chat, cx| chat.save_tool_image(id, 0, window, cx))
                                .ok();
                        }),
                )
                .when_some(existing_file, |row, path| {
                    let reveal_label = if cfg!(target_os = "windows") {
                        tr("Show in Explorer")
                    } else {
                        tr("Show in Finder")
                    };
                    let reveal_path = path.clone();
                    row.child(
                        ui::text_button(("claude-img-reveal", id), reveal_label, false, ui)
                            .on_click(move |_, _, cx| {
                                flux_base::system_open::reveal_path(&reveal_path, cx)
                            }),
                    )
                    .child(
                        ui::text_button(
                            ("claude-img-open-sys", id),
                            tr("Open in System App"),
                            false,
                            ui,
                        )
                        .on_click(move |_, _, cx| {
                            flux_base::system_open::open_with_system(&path, cx)
                        }),
                    )
                })
        });
        let status = (preview.is_none() && image_count == 0 && actions.is_none()).then(|| {
            let text = tool
                .result
                .as_ref()
                .map(|r| r.text.trim())
                .filter(|text| !text.is_empty() && revised_prompt.as_deref() != Some(*text));
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .children(state_mark(tool.state, ui))
                .child(text.map_or_else(
                    || tr("Image unavailable").to_string(),
                    |text| clip_chars(tr(text), 400),
                ))
        });
        let prompt = revised_prompt
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(|text| {
                let expanded = self.state.expanded(id, false);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id(("claude-img-revised", id))
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .cursor_pointer()
                            .hover(move |style| style.text_color(ui.foreground))
                            .child(
                                flux_base::icons::chevron(
                                    if expanded { 1. } else { 0. },
                                    ui.text_muted,
                                )
                                .size(px(12.)),
                            )
                            .child(tr("Generation prompt"))
                            .on_click(self.toggle(id, expanded)),
                    )
                    .children(
                        self.fold(
                            id,
                            expanded,
                            Some(
                                div()
                                    .pl_4()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.text_muted)
                                    .child(self.marked(id, text.to_string()))
                                    .into_any_element(),
                            ),
                        ),
                    )
            });
        card.children(preview)
            .children(status)
            .children(actions)
            .children(prompt)
            .into_any_element()
    }

    /// Clickable preview strip for `ToolResult.images` (click → opens in an `ImageView` tab).
    pub(in crate::ui::transcript) fn tool_images_strip(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        max_w: f32,
        max_h: f32,
        with_save_button: bool,
    ) -> Option<AnyElement> {
        let images = tool.result.as_ref().map(|r| &r.images)?;
        if images.is_empty() {
            return None;
        }
        let ui = self.ui;
        let max_side = if matches!(tool.call, ToolCall::ImageGeneration { .. }) {
            GEN_PREVIEW_MAX_W as u32 * 2
        } else {
            TOOL_THUMB_MAX_SIDE
        };
        let shown = |width: u32, height: u32| {
            if with_save_button {
                preview_dimensions(width, height, max_w, max_h)
            } else {
                let scale = (max_w / width as f32).min(max_h / height as f32);
                (width as f32 * scale, height as f32 * scale)
            }
        };
        let previews: Vec<AnyElement> = images
            .iter()
            .enumerate()
            .filter_map(|(index, picture)| {
                let thumb = self.thumbnail(id, index, picture, max_side);
                let (shown_w, shown_h, content): (f32, f32, AnyElement) = match thumb {
                    Some(DecodedThumb::Ready {
                        image,
                        width,
                        height,
                    }) => {
                        let (w, h) = shown(*width, *height);
                        (
                            w,
                            h,
                            img(gpui::ImageSource::Render(image.clone()))
                                .size_full()
                                .object_fit(gpui::ObjectFit::Contain)
                                .into_any_element(),
                        )
                    }
                    Some(
                        DecodedThumb::Released { width, height }
                        | DecodedThumb::Reloading { width, height },
                    ) => {
                        let (w, h) = shown(*width, *height);
                        (
                            w,
                            h,
                            div()
                                .size_full()
                                .bg(UiColors::tint(ui.foreground, 0.05))
                                .into_any_element(),
                        )
                    }
                    Some(DecodedThumb::Loading) | None => (
                        160.0_f32.min(max_w),
                        120.0_f32.min(max_h),
                        div()
                            .size_full()
                            .bg(UiColors::tint(ui.foreground, 0.05))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr("Loading…"))
                            .into_any_element(),
                    ),
                    Some(DecodedThumb::Failed) => return None,
                };
                let chat_open = self.chat.clone();
                let tile = div()
                    .id(SharedString::from(format!(
                        "claude-tool-image-{id}-{index}"
                    )))
                    .w(px(shown_w))
                    .max_w_full()
                    .h(px(shown_h))
                    .rounded(px(RADIUS_MD))
                    .overflow_hidden()
                    .bg(UiColors::tint(ui.foreground, 0.04))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .hover(move |style| style.border_color(ui.accent))
                    .tooltip(ui::tooltip(tr("Open in Tab"), None))
                    .child(content)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        chat_open
                            .update(cx, |chat, cx| chat.open_tool_image(id, index, cx))
                            .ok();
                    });
                if !with_save_button {
                    return Some(tile.into_any_element());
                }
                let chat_save = self.chat.clone();
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_1()
                        .child(tile)
                        .child(
                            div()
                                .id(SharedString::from(format!(
                                    "claude-tool-image-save-{id}-{index}"
                                )))
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(RADIUS_SM))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .cursor_pointer()
                                .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                                .child(icon(IconName::Download, ui.text_muted).size(px(11.)))
                                .child(tr("Save As…"))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    chat_save
                                        .update(cx, |chat, cx| {
                                            chat.save_tool_image(id, index, window, cx)
                                        })
                                        .ok();
                                }),
                        )
                        .into_any_element(),
                )
            })
            .collect();
        if previews.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .when(!with_save_button, |row| row.justify_center())
                .gap_2()
                .children(previews)
                .into_any_element(),
        )
    }

    /// Output in the code font, clipped to a few lines with "Show more".
    fn output_lines(&self, id: EntryId, text: &str, color: Hsla) -> AnyElement {
        self.output_lines_with(id, text, color, false)
    }

    /// Output a search goes through (a command's): its matches marked.
    fn marked_output_lines(&self, id: EntryId, text: &str, color: Hsla) -> AnyElement {
        self.output_lines_with(id, text, color, true)
    }

    fn output_lines_with(&self, id: EntryId, text: &str, color: Hsla, marked: bool) -> AnyElement {
        let ui = self.ui;
        let unclipped =
            self.state.unclipped.contains(&id) || self.state.search_current() == Some(id);
        let (shown, hidden) = if unclipped {
            (text, 0)
        } else {
            clip_lines(text, CLIP_LINES)
        };
        let text_box = if marked && self.state.search.is_some() {
            code_box("", color, ui).child(self.marked(id, shown.to_string()))
        } else {
            code_box(shown, color, ui)
        };
        div()
            .flex()
            .flex_col()
            .child(text_box)
            .children((hidden > 0).then(|| self.show_more(id, hidden)))
            .into_any_element()
    }

    pub(in crate::ui::transcript) fn show_more(&self, id: EntryId, hidden: usize) -> AnyElement {
        let ui = self.ui;
        let chat = self.chat.clone();
        div()
            .id(("claude-show-more", id))
            .mt_1()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.accent_text)
            .cursor_pointer()
            .hover(|style| style.underline())
            .child(trn(hidden, "Show {n} more line", "Show {n} more lines"))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                chat.update(cx, |chat, cx| {
                    chat.shown_transcript_mut().unclipped.insert(id);
                    chat.shown_transcript_mut().invalidate();
                    cx.notify();
                })
                .ok();
            })
            .into_any_element()
    }

    // --- Notices and the ends of turns ---

    fn notice(&self, id: EntryId, notice: &Notice) -> AnyElement {
        let ui = self.ui;
        match notice {
            Notice::Interrupted => notice_row(IconName::Stop, tr("Interrupted"), ui.dim, ui),
            Notice::Compacted {
                pre_tokens,
                post_tokens,
                ..
            } => {
                let label = match (pre_tokens, post_tokens) {
                    (Some(pre), Some(post)) => trf(
                        "Conversation compacted · {0} → {1} tokens",
                        &[&format_tokens(*pre), &format_tokens(*post)],
                    ),
                    _ => tr("Conversation compacted").to_string(),
                };
                separator(label, ui)
            }
            Notice::Retrying {
                attempt,
                max,
                error,
            } => {
                let label = trf("Retrying ({0} of {1})…", &[attempt, max]);
                let label = match error {
                    Some(error) => format!("{label} {error}"),
                    None => label,
                };
                notice_row(IconName::Refresh, label, ui.warning, ui)
            }
            Notice::Error { kind, text } => self.error(id, kind, text),
            Notice::Denied { tool, message } => {
                let label = trf("{0} was refused", &[tool]);
                div()
                    .flex()
                    .flex_col()
                    .child(notice_row(IconName::Warning, label, ui.warning, ui))
                    .when(!message.is_empty(), |column| {
                        column.child(
                            div()
                                .pl(px(DETAIL_INSET))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(clip_chars(message, 300)),
                        )
                    })
                    .into_any_element()
            }
            Notice::Info { level, text } => {
                let (name, color) = match level.as_str() {
                    "warning" | "high" => (IconName::Warning, ui.warning),
                    _ => (IconName::Info, ui.info),
                };
                notice_row(name, text.clone(), color, ui)
            }
            Notice::LocalCommand { text, raw } => self.local_command(text, raw),
            Notice::Exited { code, stderr } => self.exited(id, *code, stderr),
            Notice::Blocked { country } => self.blocked(id, country.as_ref()),
        }
    }

    /// The country check kept Claude from going or stopped it (part «Флаг страны»). The last such
    /// note, while the block lasts, is a callout of the block in force — the flag (a warning sign
    /// when the country is unknown), why, "Check Again" — as the field's banner says it. Once
    /// Claude is allowed again, or a later note took over, it is a quiet line of what was.
    fn blocked(&self, id: EntryId, country: Option<&String>) -> AnyElement {
        let ui = self.ui;
        let lead = |country: Option<&String>, size: f32| match country {
            Some(code) => div()
                .text_size(px(size))
                .child(region_guard::flag(code))
                .into_any_element(),
            None => icon(IconName::Warning, ui.warning)
                .size(px(size))
                .into_any_element(),
        };
        let latest = self
            .model
            .entries
            .iter()
            .rev()
            .find(|entry| matches!(entry.kind, EntryKind::Notice(Notice::Blocked { .. })))
            .map(|entry| entry.id);
        let agent_name = self.descriptor.name.as_str();
        let Some(live) = self.block.as_ref().filter(|_| latest == Some(id)) else {
            let label = match country {
                Some(code) => trf(
                    "{0} was blocked: the IP address was in {1}.",
                    &[&agent_name, &region_guard::country_label(code)],
                ),
                None => trf(
                    "{0} was blocked: Flux couldn't find out the country of the IP address.",
                    &[&agent_name],
                ),
            };
            return div()
                .min_h(px(ROW_HEIGHT))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(
                    div()
                        .flex_none()
                        .w(px(16.))
                        .flex()
                        .justify_center()
                        .child(lead(country, 13.)),
                )
                .child(div().min_w_0().child(label))
                .into_any_element();
        };
        let action = if live.checking {
            ui::primary_button(
                "claude-region-check",
                tr("Checking the country…"),
                false,
                ui,
            )
        } else {
            ui::primary_button("claude-region-check", tr("Check Again"), true, ui)
                .on_click(|_, _, cx| region_guard::check_again(cx))
        };
        callout_box(
            lead(live.refusal.country.as_ref(), 14.),
            trf("{0} is blocked", &[&agent_name]),
            Some(live.refusal.reason().into()),
            None,
            ui.warning,
            Some(action.into_any_element()),
            ui,
        )
    }

    /// The reply of a local slash command: `/context` as a breakdown, the rest as text.
    fn local_command(&self, text: &str, raw: &Value) -> AnyElement {
        let ui = self.ui;
        let context = &raw["context_usage"];
        if let (Some(total), Some(max)) = (
            context["total_tokens"].as_u64(),
            context["raw_max_tokens"].as_u64(),
        ) {
            let fraction = if max == 0 {
                0.
            } else {
                (total as f32 / max as f32).clamp(0., 1.)
            };
            let categories: Vec<(String, u64)> = context["categories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|category| category["kind"] != "free")
                .filter_map(|category| {
                    Some((
                        category["name"].as_str()?.to_string(),
                        category["tokens"].as_u64()?,
                    ))
                })
                .filter(|(_, tokens)| *tokens > 0)
                .collect();
            return div()
                .flex()
                .flex_col()
                .gap_1p5()
                .p(px(10.))
                .rounded(px(CARD_RADIUS))
                .border_1()
                .border_color(ui.divider)
                .bg(ui.input_background)
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(theme::TEXT_SM))
                        .child(div().font_weight(FontWeight::MEDIUM).child(tr("Context")))
                        .child(div().text_color(ui.text_muted).child(trf(
                            "{0} of {1} tokens",
                            &[&format_tokens(total), &format_tokens(max)],
                        ))),
                )
                .child(
                    div()
                        .h(px(6.))
                        .rounded(px(3.))
                        .bg(UiColors::tint(ui.foreground, 0.08))
                        .child(
                            div()
                                .h_full()
                                .rounded(px(3.))
                                .w(gpui::relative(fraction))
                                .bg(ui.accent),
                        ),
                )
                .children(categories.into_iter().map(|(name, tokens)| {
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(name)
                        .child(format_tokens(tokens))
                }))
                .into_any_element();
        }
        if text.trim().is_empty() {
            return div().into_any_element();
        }
        code_box(text.trim_end(), ui.text_muted, ui).into_any_element()
    }

    /// The end of a turn: the "Done" card when it changed files, else a quiet line — how long it
    /// took (and why it ended, when it didn't end well), Copy for its answer.
    fn turn_end(&self, id: EntryId, summary: &TurnSummary) -> AnyElement {
        let files = self.model.turn_changes(id);
        if files.is_empty() {
            return self.turn_footer(id, summary);
        }
        self.done_card(id, summary, &files)
    }

    fn turn_footer(&self, id: EntryId, summary: &TurnSummary) -> AnyElement {
        let ui = self.ui;
        let (name, color) = turn_mark(summary, ui);
        let cost = turn_cost(summary);
        let answer = self.turn_answer(id);
        let group: SharedString = format!("claude-turn-{id}").into();
        let copied = self.state.just_copied(id);
        div()
            .id(("claude-turn-end", id))
            .group(group.clone())
            .h(px(22.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_XS))
            .text_color(if summary.is_error && !stopped(summary) {
                ui.warning
            } else {
                ui.dim
            })
            .child(icon(name, color).size(px(12.)))
            .child(turn_label(summary))
            .when_some(cost, |line, cost| line.tooltip(ui::tooltip(cost, None)))
            .child(div().flex_1())
            .children(answer.map(|answer| {
                div()
                    .id(("claude-turn-copy", id))
                    .when(!copied, |corner| {
                        corner
                            .opacity(0.)
                            .group_hover(group.clone(), |style| style.opacity(1.))
                    })
                    .child(self.copy_button(id, answer))
            }))
            .into_any_element()
    }

    /// The answer of the turn ending at `turn_end`: its last text, to copy.
    fn turn_answer(&self, turn_end: EntryId) -> Option<String> {
        let entries = &self.model.entries;
        let end = entries.iter().position(|entry| entry.id == turn_end)?;
        entries[..end]
            .iter()
            .rev()
            .take_while(|entry| !matches!(entry.kind, EntryKind::TurnEnd(_) | EntryKind::User(_)))
            .find_map(|entry| match &entry.kind {
                EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(text.clone()),
                _ => None,
            })
    }
}

/// Web addresses and plugins' links (part 10.3) in a message, outside its `mentions`, in their
/// order: `TRACK-142` goes to its task, with its tooltip.
fn message_links(
    display: &str,
    mentions: &[std::ops::Range<usize>],
) -> Vec<(std::ops::Range<usize>, flux_base::links::Target)> {
    let mut links: Vec<_> = flux_base::links::web_links(display)
        .into_iter()
        .filter(|url| {
            !mentions
                .iter()
                .any(|r| r.start < url.end && url.start < r.end)
        })
        .map(|url| {
            let target = flux_base::links::Target::Url(display[url.clone()].to_string());
            (url, target)
        })
        .collect();
    let taken: Vec<_> = mentions
        .iter()
        .cloned()
        .chain(links.iter().map(|(range, _)| range.clone()))
        .collect();
    links.extend(flux_base::links::plugin_targets(display, &taken));
    links.sort_by_key(|(range, _)| range.start);
    links
}
