use flux_plugin::api::ui::{Element, ElementKind, Look, ToggleSpec, ToggleStyle};

use gpui::prelude::*;
use gpui::{AnyElement, App, Bounds, Context, Div, IntoElement, Pixels, Window, div, px};

use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::ui::view::{
    CONTENT_INSET, Chrome, DIALOG_PADDING, PART_INSET, Parent, PluginView, Walk, empty_state,
    is_whole,
};

/// A side of a window when the plugin gives no width.
const PANE_WIDTH: f32 = 220.;

/// A column of cards in a row of them is never narrower: the row scrolls sideways instead.
const CARD_COLUMN_MIN_WIDTH: f32 = 220.;

impl PluginView {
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
        if self.has_strips(&view.elements)
            && let Some(root) = walk.enter(0)
        {
            return self
                .render_stack(&mut walk, &root.children, self.place(), 0, window, cx)
                .when(shown < 1., |content| content.opacity(shown))
                .into_any_element();
        }
        // Sides and pages, a step over the landscape: they go to the window's edges.
        let whole = self.look(0).is_some_and(is_whole)
            || view
                .elements
                .first()
                .is_some_and(|root| self.holds_whole(root));
        let root = self.render_element(&mut walk, 0, Parent::Root, window, cx);
        if whole && !self.natural_height() {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .when(shown < 1., |content| content.opacity(shown))
                .child(root)
                .into_any_element();
        }
        self.render_scroll(root, &view.elements, shown)
    }

    /// The room the root scrolls in, by the window it is in.
    fn render_scroll(&self, root: AnyElement, elements: &[Element], shown: f32) -> AnyElement {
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
                    .px(px(DIALOG_PADDING))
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
                    .px(px(DIALOG_PADDING))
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
            let tree_last = elements
                .first()
                .and_then(|root| root.children.last())
                .and_then(|last| elements.get(*last as usize))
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

    /// The root is a column with strips at its edges, or its toolbar is in the window's header.
    fn has_strips(&self, elements: &[Element]) -> bool {
        let Some(root) = elements.first() else {
            return false;
        };
        let strip = |&child: &u32| {
            let look = self.look(child as usize);
            matches!(look, Some(Look::Bar | Look::Footer)) || look.is_some_and(is_whole)
        };
        matches!(root.kind, ElementKind::Column)
            && self.look(0).is_none()
            && (self.header.is_some() || root.children.iter().any(strip))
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
        if parent.is_row() && self.trailing_pane_hidden(index) {
            walk.leave();
            return div().into_any_element();
        }
        let drawn = match &element.kind {
            ElementKind::Column | ElementKind::Row | ElementKind::Toolbar => {
                self.render_container(walk, element, index, parent, window, cx)
            }
            _ => self.render_leaf(element, index, parent, window, cx),
        };
        walk.leave();
        self.placed(drawn, element, index, parent, cx)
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
        !self.natural(index) && self.holds_tree.get(index).copied().unwrap_or(false)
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
        cx: &App,
    ) -> AnyElement {
        let block = match self.placed_part(element, index, parent, cx) {
            Some(block) => block,
            None if parent.is_row() => self.placed_in_row(element, index),
            None => self.placed_in_column(element, index, parent),
        };
        block
            .on_children_prepainted(self.record_place(&element.id))
            .child(drawn_element)
            .into_any_element()
    }

    /// Where the element was drawn: a plugin's picker opens under it (part 10.3).
    pub(in crate::ui::view) fn record_place(
        &self,
        id: &str,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let (bounds, id) = (self.element_bounds.clone(), id.to_string());
        move |children, _, _| {
            if let Some(drawn) = children.first() {
                bounds.borrow_mut().insert(id.clone(), *drawn);
            }
        }
    }

    /// The place of a part of a window (API 0.12); none — the element is an ordinary one.
    fn placed_part(
        &self,
        element: &Element,
        index: usize,
        parent: Parent,
        cx: &App,
    ) -> Option<Div> {
        let look = self.look(index)?;
        let ui = Theme::ui(cx);
        let row = parent.is_row();
        let inset = |block: Div| match parent.insets() {
            // A dialog's content lines up with its title.
            true if self.chrome == Chrome::Dialog => block.px(px(CONTENT_INSET)),
            true => block.px(px(PART_INSET)),
            false => block,
        };
        let line = || div().w_full().flex_none().flex().flex_col();
        Some(match look {
            Look::Pane if row => {
                let first = self.is_first(index);
                let corners = self.window_corners(index, cx);
                let mut width = self.style_width(index).unwrap_or(PANE_WIDTH);
                if !first
                    && self.chrome == Chrome::Window
                    && self
                        .content_bounds
                        .get()
                        .is_some_and(|bounds| f32::from(bounds.size.width) < 960.)
                {
                    width = width.min(290.);
                }
                div()
                    .flex_none()
                    .w(px(width))
                    .h_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .bg(ui.island)
                    .rounded_bl(corners.bottom_left)
                    .rounded_br(corners.bottom_right)
                    .border_color(ui.divider)
                    .map(|pane| match first {
                        true => pane.border_r_1(),
                        false => pane.border_l_1(),
                    })
            }
            look if is_whole(look) && row => div().flex_1().min_w_0().h_full().min_h_0(),
            look if is_whole(look) => div().w_full().flex_1().min_h_0(),
            Look::Paper => div()
                .w_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col(),
            // Cards side by side share the row.
            Look::Card | Look::ChosenCard if row => div().flex_1().min_w_0().flex().flex_col(),
            Look::Group | Look::Card | Look::ChosenCard => inset(line()),
            Look::Setting => line(),
            Look::Navigation => match parent.insets() {
                true => line().px(px(8.)),
                false => line(),
            },
            Look::Segments if parent == Parent::Strip => div().flex_1().min_w_0().flex().flex_col(),
            Look::Segments if row => div().flex_none(),
            // Another section of the page begins with it.
            Look::Segments => line()
                .items_start()
                .when(parent.insets(), |block| block.px(px(self.content_inset())))
                .when(!self.is_first(index), |block| block.pt(px(8.)).pb(px(4.))),
            Look::Chips if row && matches!(element.kind, ElementKind::Button(_)) => {
                div().flex_none()
            }
            Look::Chips if row => div().flex_1().min_w_0(),
            Look::Chips => inset(line()),
            Look::Bar | Look::Footer if matches!(element.kind, ElementKind::Row) => inset(line()),
            _ => return None,
        })
    }

    /// The element is the first of its row: a side at the left of the window.
    fn is_first(&self, index: usize) -> bool {
        self.view.as_ref().is_some_and(|view| {
            view.elements
                .iter()
                .any(|element| element.children.first() == Some(&(index as u32)))
        })
    }

    /// A trailing right-hand pane in a three-column large window hides when the window is narrow
    /// so the center page stays readable.
    pub(in crate::ui::view) fn trailing_pane_hidden(&self, index: usize) -> bool {
        if self.chrome != Chrome::Window
            || self.look(index) != Some(Look::Pane)
            || self.is_first(index)
        {
            return false;
        }
        let narrow = self
            .content_bounds
            .get()
            .is_some_and(|bounds| f32::from(bounds.size.width) < 780.);
        if !narrow {
            return false;
        }
        self.view.as_ref().is_some_and(|view| {
            view.elements.iter().any(|parent| {
                matches!(parent.kind, ElementKind::Row)
                    && parent.children.len() >= 3
                    && parent.children.last() == Some(&(index as u32))
            })
        })
    }

    fn grows(&self, element: &Element, index: usize) -> bool {
        match element.kind {
            ElementKind::Spacer => true,
            ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_) => {
                !self.natural(index)
            }
            ElementKind::Column | ElementKind::Row => self.fills(index),
            _ => false,
        }
    }

    fn placed_in_row(&self, element: &Element, index: usize) -> Div {
        let grows = self.grows(element, index);
        match element.kind {
            // Trees side by side share the row's width and take its whole height; a column of
            // cards keeps a readable width.
            _ if grows && self.fills(index) => {
                let cards = self.has_cards(index);
                div()
                    .flex_1()
                    .map(|block| match (self.style_width(index), cards) {
                        (Some(width), _) => block.min_w(px(width)),
                        (None, true) => block.min_w(px(CARD_COLUMN_MIN_WIDTH)),
                        (None, false) => block.min_w_0(),
                    })
                    .min_h_0()
                    .flex()
                    .flex_col()
            }
            // A field takes the room left in a row; text gives way and truncates.
            _ if grows => div().flex_1(),
            ElementKind::TextField(_) => {
                let block = div().min_w_0().flex().flex_col();
                match self.style_width(index) {
                    Some(width) => block.w(px(width)).flex_shrink(),
                    None => block.flex_1(),
                }
            }
            // A column of text in a row (a chat's header: the title over the subtitle) takes
            // the room left, its lines truncating, rather than none; so does a header.
            ElementKind::Column | ElementKind::Header(_) => {
                div().flex_1().min_w_0().flex().flex_col()
            }
            ElementKind::Text(_) | ElementKind::Markdown(_) => div().min_w_0().flex_shrink(),
            _ => div().flex_none(),
        }
    }

    fn placed_in_column(&self, element: &Element, index: usize, parent: Parent) -> Div {
        // In a column, text, fields and buttons line up with the title; a tree, a toolbar, a
        // divider span the island as in the file tree.
        let inset = parent.insets()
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
            )
            && !(matches!(element.kind, ElementKind::Row)
                && (self.holds_whole(element) || (self.has_cards(index) && self.to_the_edges())));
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
        let block = div()
            .when(inset, |block| block.px(px(self.content_inset())))
            .w_full()
            .flex()
            .flex_col()
            .when(keeps_width, |block| match parent {
                Parent::Middle => block.items_center(),
                _ => block.items_start(),
            });
        match self.grows(element, index) {
            true => block.flex_1().min_h_0(),
            false => block.flex_none(),
        }
    }

    /// The view has a chat's feed, strips, sides or a page: they go to the edges of a tab.
    pub(in crate::ui::view) fn to_the_edges(&self) -> bool {
        if !self.conversations.is_empty() {
            return true;
        }
        self.view.as_ref().is_some_and(|view| {
            self.look(0).is_some_and(is_whole)
                || self.has_strips(&view.elements)
                || view
                    .elements
                    .first()
                    .is_some_and(|root| self.holds_whole(root))
        })
    }

    /// Sides or a page stand in it: they go to its edges.
    pub(in crate::ui::view) fn holds_whole(&self, element: &Element) -> bool {
        element
            .children
            .iter()
            .any(|&child| self.look(child as usize).is_some_and(is_whole))
    }
}
