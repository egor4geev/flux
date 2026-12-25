use std::collections::HashSet;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Element, ElementKind, HeaderSpec, ImageSpec, ToggleSpec, ToggleStyle};

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, ElementId, FontWeight, IntoElement, SharedString, Window, div,
    px,
};

use crate::base::actions::Hide;
use crate::base::components::{self as ui, GAP};
use crate::base::icons::IconName;
use crate::base::markdown;
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::model::view::{MAX_DEPTH, single_line};
use crate::ui::view::{
    CONTENT_INSET, CancelField, Chrome, FIELD_CONTEXT, FieldInput, Parent, PluginView, ROW_INSET,
    SubmitField, TEXT_SIZE, empty_state, own_axis_only, styled,
};

const HEADER_HEIGHT: f32 = 40.;

/// An `avatar` element (API 0.5): the size of a chat header's.
const HEADER_AVATAR: f32 = 36.;

/// A `header` element's (API 0.5): a chat's over its feed, a profile's large one.
const HEADER_ELEMENT_AVATAR: f32 = 34.;

const PROFILE_AVATAR: f32 = 72.;

/// The toolbar: a row of buttons under the title.
const TOOLBAR_HEIGHT: f32 = 34.;

/// Between the items of a toolbar: a dropdown, a checkbox and a button don't touch.
const TOOLBAR_GAP: f32 = 6.;

/// Between the blocks of a column, as the paragraphs of the Notifications window and the chat.
const BLOCK_GAP: f32 = 10.;

/// Between the items of a row; a row that doesn't fit wraps, its lines this far apart.
const ROW_GAP: f32 = 8.;

const ROW_LINE_GAP: f32 = 6.;

/// Around a divider in a column: the blocks' gap and this more on each side — a new section.
const DIVIDER_MARGIN: f32 = 4.;

/// A board's column (a column holding a tree of cards, in a row): a lane under its cards.
const LANE_PADDING: f32 = 6.;

/// A column of cards in a row of them is never narrower: the row scrolls sideways instead.
const CARD_COLUMN_MIN_WIDTH: f32 = 220.;

impl PluginView {
    pub(in crate::ui::view) fn render_header(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(CONTENT_INSET))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_0p5()
            .child(
                ui::section_label(self.title.clone(), ui)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            )
            // The left island's tools have no Hide in their headers: their icons and ⇧Esc hide
            // them.
            .when(self.chrome != Chrome::Left, |header| {
                header.child(
                    ui::icon_button("plugin-view-hide", IconName::ChevronRight, ui)
                        .tooltip(ui::tooltip(
                            tr("Hide"),
                            ui::shortcut_in(&Hide, &self.focus_handle, window, cx),
                        ))
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Hide), cx)),
                )
            })
    }

    /// The view's content: the root and what it holds, `shown` of the way faded in
    /// ([`PluginView::screen_shown`]).
    pub(in crate::ui::view) fn render_content(
        &self,
        shown: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(view) = &self.view else {
            // A Settings block waits for its plugin without a word: the page has its own.
            return match self.chrome {
                Chrome::Settings => div().into_any_element(),
                _ => empty_state(tr("Nothing to show"), ui).into_any_element(),
            };
        };
        if view.elements.is_empty() {
            return match self.chrome {
                Chrome::Settings => div().into_any_element(),
                _ => empty_state(tr("Nothing to show"), ui).into_any_element(),
            };
        }
        let mut drawn = HashSet::new();
        let root = self.render_element(&view.elements, 0, Parent::Root, 0, &mut drawn, window, cx);
        match self.chrome {
            // The page scrolls: the block is as tall as its content.
            Chrome::Settings => {
                return div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            // A gallery takes the height the dialog has left and scrolls by itself.
            Chrome::Dialog if self.holds_gallery => {
                return div()
                    .size_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .pb_3()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            // As tall as the content until the dialog stops growing, then it scrolls.
            Chrome::Dialog => {
                return div()
                    .id("plugin-view-content")
                    .w_full()
                    .min_h_0()
                    .flex_shrink()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pb_5()
                    .when(shown < 1., |content| content.opacity(shown))
                    .child(root)
                    .into_any_element();
            }
            Chrome::Island | Chrome::Tab | Chrome::Left | Chrome::Window => {}
        }
        if self.holds_tree.first().copied().unwrap_or(false) {
            // A tree scrolls by itself and takes the height left. What comes under it (a button
            // at the foot: FluxGram's Add Chat) keeps the island's bottom gap; a tree at the very
            // end has its own.
            let tree_last = view
                .elements
                .first()
                .and_then(|root| root.children.last())
                .and_then(|last| view.elements.get(*last as usize))
                .is_some_and(|last| {
                    matches!(
                        last.kind,
                        ElementKind::Tree(_)
                            | ElementKind::Conversation(_)
                            | ElementKind::Gallery(_)
                    )
                });
            div()
                .size_full()
                .flex()
                .flex_col()
                .pt_1()
                .when(!tree_last, |content| content.pb_3())
                .when(shown < 1., |content| content.opacity(shown))
                .child(root)
                .into_any_element()
        } else {
            div()
                .id("plugin-view-content")
                .size_full()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .pt_1()
                .pb_3()
                .when(shown < 1., |content| content.opacity(shown))
                .child(root)
                .into_any_element()
        }
    }

    /// An element and its children. Each element is drawn once and no deeper than
    /// [`MAX_DEPTH`]: a view with a cycle in it stays harmless.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::view) fn render_element(
        &self,
        elements: &[Element],
        index: usize,
        parent: Parent,
        depth: usize,
        drawn: &mut HashSet<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(element) = elements.get(index) else {
            return div().into_any_element();
        };
        if depth > MAX_DEPTH || !drawn.insert(index) {
            return div().into_any_element();
        }
        // A dialog and a Settings block keep their content's height: nothing in them takes the
        // height left.
        let natural = self.natural_height();
        let holds_tree = !natural && self.holds_tree.get(index).copied().unwrap_or(false);
        let mut children =
            |window: &mut Window, cx: &mut Context<Self>, parent: Parent| -> Vec<AnyElement> {
                element
                    .children
                    .iter()
                    .map(|&child| {
                        self.render_element(
                            elements,
                            child as usize,
                            parent,
                            depth + 1,
                            drawn,
                            window,
                            cx,
                        )
                    })
                    .collect()
            };
        let id = element.id.as_str();
        let drawn_element = match &element.kind {
            // A column of cards in a row is a board's lane: a tinted surface under its heading and
            // cards, as the columns of Tracker's board.
            ElementKind::Column
                if parent == Parent::Row
                    && self.holds_cards.get(index).copied().unwrap_or(false) =>
            {
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(LANE_PADDING))
                    .pt(px(LANE_PADDING + 2.))
                    .rounded(px(ui::RADIUS_LG))
                    .bg(UiColors::tint(ui.foreground, 0.035))
                    .children(children(window, cx, Parent::Column))
                    .into_any_element()
            }
            ElementKind::Column => div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(BLOCK_GAP))
                .when(holds_tree, |column| column.flex_1().min_h_0())
                .children(children(window, cx, Parent::Column))
                .into_any_element(),
            // A row of trees (a board's columns, each a heading and a tree) takes the height left,
            // and its children stretch down it: each tree scrolls by itself.
            // A row of columns of cards (a board) keeps each column readable and scrolls sideways
            // when the tab is too narrow for all of them — by a sideways swipe or Shift+wheel: a
            // scroll down over the board goes to its lanes.
            ElementKind::Row if self.holds_cards.get(index).copied().unwrap_or(false) => div()
                .id(SharedString::from(format!("plugin-row-{id}")))
                .w_full()
                .min_w_0()
                .flex_1()
                .min_h_0()
                .flex()
                .gap(px(ROW_GAP + 2.))
                .px(px(ROW_INSET))
                .pb(px(ROW_INSET))
                .overflow_x_scroll()
                .map(own_axis_only)
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Row => div()
                .w_full()
                .min_w_0()
                .flex()
                .gap(px(ROW_GAP))
                // Without an alignment a flex row stretches its children (taffy's default).
                .map(|row| match holds_tree {
                    true => row.flex_1().min_h_0(),
                    // Buttons that don't fit go on the next line rather than off the edge.
                    false => row.items_center().flex_wrap().gap_y(px(ROW_LINE_GAP)),
                })
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Toolbar => div()
                .flex_none()
                .w_full()
                .h(px(TOOLBAR_HEIGHT))
                .px(px(ROW_INSET))
                .flex()
                .items_center()
                .gap(px(TOOLBAR_GAP))
                .children(children(window, cx, Parent::Row))
                .into_any_element(),
            ElementKind::Text(spans) => div()
                .min_w_0()
                .text_size(px(TEXT_SIZE))
                .when(parent == Parent::Row, |text| text.truncate())
                .child(styled(spans, ui, false, parent == Parent::Row))
                .into_any_element(),
            ElementKind::Markdown(_) => match self.markdown.get(id) {
                Some(markdown) => div()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .child(markdown::render(
                        &markdown.blocks,
                        ui.foreground,
                        Theme::get(cx),
                    ))
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Button(spec) => self.render_button(id, spec, cx),
            ElementKind::TextField(_) => match self.fields.get(id).map(|field| &field.input) {
                Some(FieldInput::Line(input)) => {
                    let element = id.to_string();
                    // In a row, as the project search query: the field takes the row's width.
                    let cancelled = element.clone();
                    div()
                        .key_context(FIELD_CONTEXT)
                        .w_full()
                        .flex()
                        .items_center()
                        .on_action(cx.listener(move |this, _: &SubmitField, _, cx| {
                            this.submit_field(&element, cx)
                        }))
                        .on_action(cx.listener(move |this, _: &CancelField, _, cx| {
                            this.cancel_field(&cancelled, cx)
                        }))
                        .child(div().flex_1().min_w_0().flex().child(input.clone()))
                        .into_any_element()
                }
                Some(FieldInput::Lines(input)) => self.render_lines(id, input, cx),
                None => div().into_any_element(),
            },
            ElementKind::Toggle(spec) => self.render_toggle(id, spec, parent, cx),
            ElementKind::Tree(spec) => self.render_tree(id, spec, cx),
            ElementKind::Divider => match parent {
                Parent::Row => div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(16.))
                    .mx_1()
                    .bg(ui.divider)
                    .into_any_element(),
                _ => ui::divider(ui)
                    .mx(px(GAP))
                    .my(px(DIVIDER_MARGIN))
                    .into_any_element(),
            },
            ElementKind::Spacer => div().flex_1().into_any_element(),
            ElementKind::Progress(fraction) => div()
                .w_full()
                .flex()
                .flex_col()
                .child(progress_bar(
                    match fraction {
                        Some(done) => Progress::Fraction(*done),
                        None => Progress::Indeterminate,
                    },
                    ui,
                ))
                .into_any_element(),
            ElementKind::Badge(spec) => self.render_badge(id, spec, cx),
            ElementKind::Properties(properties) => self.render_properties(id, properties, cx),
            ElementKind::Image(spec) => self.render_image(id, spec, window, cx),
            ElementKind::Avatar(spec) => div()
                .flex()
                .child(crate::conversation::render_avatar(
                    spec,
                    HEADER_AVATAR,
                    &self.plugin,
                    cx.entity_id(),
                    window,
                    cx,
                ))
                .into_any_element(),
            ElementKind::Qr(text) => div()
                .w_full()
                .flex()
                .justify_center()
                .child(crate::qr::render(text))
                .into_any_element(),
            ElementKind::Header(spec) => self.render_header_element(id, spec, window, cx),
            ElementKind::Gallery(_) => match self.galleries.get(id) {
                Some((gallery, _)) => div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .when(!natural, |block| block.flex_1().min_h_0())
                    .child(gallery.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
            ElementKind::Conversation(_) => match self.conversations.get(id) {
                Some((conversation, _)) => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(conversation.clone())
                    .into_any_element(),
                None => div().into_any_element(),
            },
        };
        // In a column, text, fields and buttons line up with the title; a tree, a toolbar, a
        // divider span the island as in the file tree.
        let inset = parent != Parent::Row
            && matches!(
                element.kind,
                ElementKind::Text(_)
                    | ElementKind::Markdown(_)
                    | ElementKind::Button(_)
                    | ElementKind::TextField(_)
                    | ElementKind::Toggle(_)
                    | ElementKind::Progress(_)
                    | ElementKind::Badge(_)
                    | ElementKind::Row
            );
        let grows = matches!(element.kind, ElementKind::Spacer)
            || (!natural
                && matches!(
                    element.kind,
                    ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
                ))
            || (matches!(element.kind, ElementKind::Column | ElementKind::Row) && holds_tree);
        let block = div().when(inset, |block| block.px(px(self.content_inset())));
        let block = if parent == Parent::Row {
            match element.kind {
                // Trees side by side share the row's width and take its whole height; a column of
                // cards keeps a readable width.
                _ if grows && holds_tree => {
                    let cards = self.holds_cards.get(index).copied().unwrap_or(false);
                    block
                        .flex_1()
                        .map(|block| match cards {
                            true => block.min_w(px(CARD_COLUMN_MIN_WIDTH)),
                            false => block.min_w_0(),
                        })
                        .min_h_0()
                        .flex()
                        .flex_col()
                }
                // A field takes the room left in a row; text gives way and truncates.
                _ if grows => block.flex_1(),
                ElementKind::TextField(_) => block.flex_1().min_w_0().flex().flex_col(),
                // A column of text in a row (a chat's header: the title over the subtitle) takes
                // the room left, its lines truncating, rather than none; so does a header.
                ElementKind::Column | ElementKind::Header(_) => {
                    block.flex_1().min_w_0().flex().flex_col()
                }
                ElementKind::Text(_) | ElementKind::Markdown(_) => block.min_w_0().flex_shrink(),
                _ => block.flex_none(),
            }
        } else {
            // A flex column: the element stretches across (percentages inside a plain block
            // resolve to nothing); buttons and checkboxes keep their own width.
            let keeps_width = matches!(
                &element.kind,
                ElementKind::Button(_)
                    | ElementKind::Badge(_)
                    | ElementKind::Toggle(ToggleSpec {
                        style: ToggleStyle::Checkbox,
                        ..
                    })
            );
            let block = block
                .w_full()
                .flex()
                .flex_col()
                .when(keeps_width, |block| block.items_start());
            if grows {
                block.flex_1().min_h_0()
            } else {
                block.flex_none()
            }
        };
        // Where the element was drawn: a plugin's picker opens under it (part 10.3).
        let bounds = self.element_bounds.clone();
        let element_id = element.id.clone();
        block
            .on_children_prepainted(move |children, _, _| {
                if let Some(drawn) = children.first() {
                    bounds.borrow_mut().insert(element_id.clone(), *drawn);
                }
            })
            .child(drawn_element)
            .into_any_element()
    }

    /// A picture (API 0.5): as wide as the column lets it, up to its own size; a click is
    /// `clicked`.
    pub(in crate::ui::view) fn render_image(
        &self,
        id: &str,
        spec: &ImageSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let column = self
            .content_bounds
            .get()
            .map(|bounds| f32::from(bounds.size.width) - 2. * CONTENT_INSET)
            .filter(|width| *width > 0.)
            .unwrap_or(self.width.get() - 2. * CONTENT_INSET);
        let (width, height) = match (spec.width, spec.height) {
            (0, _) | (_, 0) => (column.min(240.), column.min(240.) * 0.75),
            (width, height) => {
                let scale = (column / width as f32).min(1.);
                (width as f32 * scale, height as f32 * scale)
            }
        };
        let picture = crate::conversation::render_picture(
            spec,
            (width.max(1.), height.max(1.)),
            &self.plugin,
            cx.entity_id(),
            window,
            cx,
        );
        let element = id.to_string();
        div()
            .id(SharedString::from(format!("plugin-image-{id}")))
            .flex_none()
            .cursor_pointer()
            .child(picture)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }))
            .into_any_element()
    }

    /// A header (API 0.5): the avatar, the title and the line under it — a chat's over its feed;
    /// `large`, a profile's top: the large avatar over the centered title and line. The whole of
    /// it is a button (`clicked`), lit while the mouse is over it.
    pub(in crate::ui::view) fn render_header_element(
        &self,
        id: &str,
        spec: &HeaderSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let avatar = spec.avatar.as_ref().map(|avatar| {
            crate::conversation::render_avatar(
                avatar,
                if spec.large {
                    PROFILE_AVATAR
                } else {
                    HEADER_ELEMENT_AVATAR
                },
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let title = div()
            .min_w_0()
            .max_w_full()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(if spec.large {
                theme::TEXT_LG
            } else {
                theme::TEXT_MD
            }))
            .text_color(ui.foreground)
            .child(single_line(&spec.title));
        let subtitle = (!spec.subtitle.is_empty()).then(|| {
            div()
                .min_w_0()
                .max_w_full()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(styled(&spec.subtitle, ui, false, true))
        });
        let element = id.to_string();
        let header = div()
            .id(ElementId::Name(format!("plugin-header-{id}").into()))
            .w_full()
            .min_w_0()
            .rounded(px(ui::RADIUS_MD))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.emit(&element, UiEvent::Clicked, cx)
            }));
        match spec.large {
            true => header
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .px(px(12.))
                .pt(px(12.))
                .pb(px(10.))
                .children(avatar.map(|avatar| avatar.mb(px(6.))))
                .child(title)
                .children(subtitle)
                .into_any_element(),
            false => header
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
                .py(px(4.))
                .children(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(title)
                        .children(subtitle),
                )
                .into_any_element(),
        }
    }
}
