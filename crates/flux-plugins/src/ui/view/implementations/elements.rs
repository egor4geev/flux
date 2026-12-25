use flux_plugin::api::ui::{Element, ElementKind, ToggleSpec, ToggleStyle};

use gpui::prelude::*;
use gpui::{AnyElement, Context, IntoElement, Window, div, px};

use crate::base::actions::Hide;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::ui::view::{CONTENT_INSET, Chrome, Parent, PluginView, ROW_INSET, Walk, empty_state};

const HEADER_HEIGHT: f32 = 40.;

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
        let mut walk = Walk::new(&view.elements);
        let root = self.render_element(&mut walk, 0, Parent::Root, window, cx);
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

    /// An element and its children, in its place among those of `parent`.
    pub(in crate::ui::view) fn render_element(
        &self,
        walk: &mut Walk,
        index: usize,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(element) = walk.enter(index) else {
            return div().into_any_element();
        };
        let drawn = match &element.kind {
            ElementKind::Column | ElementKind::Row | ElementKind::Toolbar => {
                self.render_container(walk, element, index, parent, window, cx)
            }
            _ => self.render_leaf(element, parent, window, cx),
        };
        walk.leave();
        self.placed(drawn, element, index, parent)
    }

    /// The element's children, drawn in their order.
    pub(in crate::ui::view) fn render_children(
        &self,
        walk: &mut Walk,
        element: &Element,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        element
            .children
            .iter()
            .map(|&child| self.render_element(walk, child as usize, parent, window, cx))
            .collect()
    }

    /// The element holds something that takes the height left: a tree, a conversation, a gallery.
    /// A dialog and a Settings block keep their content's height: nothing in them does.
    pub(in crate::ui::view) fn fills(&self, index: usize) -> bool {
        !self.natural_height() && self.holds_tree.get(index).copied().unwrap_or(false)
    }

    /// The element holds a tree of cards: a board, a column of it.
    pub(in crate::ui::view) fn has_cards(&self, index: usize) -> bool {
        self.holds_cards.get(index).copied().unwrap_or(false)
    }

    /// The drawn element where it stands: its insets, the room it takes; what a picker opens under.
    fn placed(
        &self,
        drawn_element: AnyElement,
        element: &Element,
        index: usize,
        parent: Parent,
    ) -> AnyElement {
        let natural = self.natural_height();
        let holds_tree = self.fills(index);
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
                    let cards = self.has_cards(index);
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
}
