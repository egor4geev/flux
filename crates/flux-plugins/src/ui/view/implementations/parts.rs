//! The parts a plugin's window is made of (API 0.12), drawn as those of Flux's own windows: sides and
//! pages, strips, groups of settings, cards, a middle over the landscape.

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Element, ElementKind, Look};
use gpui::prelude::*;
use gpui::{AnyElement, BoxShadow, ClickEvent, Context, Div, ElementId, Window, div, point, px};

use crate::base::components as ui;
use crate::base::landscape::{Surface, landscape_within};
use crate::base::theme::{Theme, UiColors};
use crate::model::view::strips;
use crate::ui::view::{BLOCK_GAP, Chrome, DIALOG_PADDING, Parent, Place, PluginView, Walk};

/// A page's distances: from its edges and between its blocks.
const PAGE_TOP: f32 = 24.;

pub(in crate::ui::view) const PAGE_SIDE: f32 = 26.;

const PAGE_BOTTOM: f32 = 34.;

const PAGE_GAP: f32 = 8.;

/// The sides of a page with a text to write.
const NOTE_SIDE: f32 = 22.;

/// The widths of a page and of what is in a middle when the plugin gives none.
const PAGE_WIDTH: f32 = 760.;

const MIDDLE_WIDTH: f32 = 400.;

const MIDDLE_SIDE: f32 = 20.;

/// A field at the right of a setting.
const FIELD_WIDTH: f32 = 220.;

/// The corners of a group and of a card.
const RADIUS: f32 = 10.;

impl PluginView {
    /// The element as a part of a window; none — its look isn't one of a container.
    pub(in crate::ui::view) fn render_part(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let look = self.look(index)?;
        let ui = Theme::ui(cx);
        Some(match look {
            Look::Pane => self
                .render_stack(walk, &element.children, Place::Island, index, window, cx)
                .pt(px(10.))
                .into_any_element(),
            Look::Page => self.render_page(walk, element, index, window, cx),
            Look::Middle | Look::Landscape => {
                self.render_middle(walk, element, index, look, window, cx)
            }
            Look::Group => self.render_group(walk, element, index, parent, window, cx),
            Look::Setting => self.render_setting(walk, element, index, window, cx),
            Look::Card | Look::ChosenCard => {
                self.render_card(walk, element, index, look == Look::ChosenCard, window, cx)
            }
            Look::Segments | Look::Chips | Look::Navigation => {
                self.render_choice(walk, element, look, parent == Parent::Strip, cx)
            }
            // Between other elements a strip is a plain row.
            Look::Bar | Look::Footer => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .when(look == Look::Footer, |row| {
                    row.pt(px(8.)).text_color(ui.text_muted)
                })
                .children(self.render_children(walk, element, parent.row(), window, cx))
                .into_any_element(),
            _ => return None,
        })
    }

    /// The children of a window or of a side: the strips at its top and bottom stay, what is
    /// between them takes the room left and scrolls when nothing in it does by itself.
    pub(in crate::ui::view) fn render_stack(
        &self,
        walk: &mut Walk,
        children: &[u32],
        place: Place,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let elements = walk.elements;
        let children: Vec<u32> = children
            .iter()
            .copied()
            .filter(|&child| Some(child as usize) != self.header)
            .collect();
        let (head, body, foot) = strips(elements, &self.styles, &children);
        let is = |child: Option<&u32>, kind: fn(&ElementKind) -> bool| {
            child
                .and_then(|&child| elements.get(child as usize))
                .is_some_and(|element| kind(&element.kind))
        };
        // A feed goes under a line; so does everything in a window and a tab.
        let feed = is(body.first(), |kind| {
            matches!(kind, ElementKind::Conversation(_))
        });
        let fills = body.iter().any(|&child| self.fills(child as usize));
        let natural = self.natural(index);
        let last = head.len();
        let head: Vec<AnyElement> = head
            .iter()
            .enumerate()
            .map(|(at, &child)| {
                let line = place == Place::Window || (feed && at + 1 == last);
                self.render_strip(walk, child as usize, place, line, window, cx)
            })
            .collect();
        let whole = |&child: &u32| {
            let child = child as usize;
            self.look(child).is_some_and(is_whole)
                || elements
                    .get(child)
                    .is_some_and(|element| self.holds_whole(element))
        };
        let ends_itself = is(body.last(), |kind| {
            matches!(
                kind,
                ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
            )
        }) || body.iter().any(whole);
        let blocks = self.render_body(walk, body, window, cx);
        let under_line =
            place == Place::Window && !head.is_empty() && self.starts_with_words(elements, body);
        let foot: Vec<AnyElement> = foot
            .iter()
            .map(|&child| self.render_foot(walk, child as usize, place, window, cx))
            .collect();
        let body = div()
            .id(ElementId::NamedInteger(
                "plugin-scroll".into(),
                index as u64,
            ))
            .w_full()
            .min_h_0()
            .flex()
            .flex_col()
            .when(!ends_itself, |body| body.gap(px(BLOCK_GAP)).pb_3())
            .when(place == Place::Dialog, |body| body.px(px(DIALOG_PADDING)))
            // Words right under the line of a strip keep away from it.
            .when(under_line, |body| body.pt(px(9.)))
            .map(|body| match (natural, fills) {
                (true, _) => body
                    .flex_shrink()
                    .when(place == Place::Dialog, |body| body.overflow_y_scroll()),
                (false, true) => body.flex_1(),
                (false, false) => body.flex_1().overflow_y_scroll(),
            })
            .children(blocks);
        div()
            .w_full()
            .min_h_0()
            .map(|stack| match natural {
                true => stack.flex_shrink(),
                false => stack.h_full(),
            })
            .flex()
            .flex_col()
            .text_color(ui.foreground)
            .children(head)
            .child(body)
            .children(foot)
    }

    /// The first of `body` is a text or a line of them, neither a board nor sides.
    fn starts_with_words(&self, elements: &[Element], body: &[u32]) -> bool {
        let Some(&first) = body.first() else {
            return false;
        };
        let first = first as usize;
        elements.get(first).is_some_and(|element| {
            matches!(element.kind, ElementKind::Text(_) | ElementKind::Row)
                && !self.has_cards(first)
                && !self.holds_whole(element)
        })
    }

    /// What is between the strips. A group right after a conversation stands over its field, in
    /// the feed's column: a question an agent asks about the chat.
    fn render_body(
        &self,
        walk: &mut Walk,
        body: &[u32],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let elements = walk.elements;
        let mut blocks = Vec::new();
        for (at, &child) in body.iter().enumerate() {
            let index = child as usize;
            let over = (self.look(index) == Some(Look::Group))
                .then(|| at.checked_sub(1).and_then(|before| body.get(before)))
                .flatten()
                .and_then(|&before| elements.get(before as usize))
                .and_then(|before| self.conversations.get(&before.id));
            let Some((conversation, _)) = over else {
                blocks.push(self.render_element(walk, index, Parent::Column, window, cx));
                continue;
            };
            let conversation = conversation.clone();
            let Some(element) = walk.enter(index) else {
                continue;
            };
            let children = self.render_children(walk, element, Parent::Block, window, cx);
            walk.leave();
            // This view is drawn before the conversation's: the card is there for its frame.
            conversation.update(cx, |conversation, _| conversation.set_over_field(children));
        }
        blocks
    }

    /// A strip under the header: a search, a choice, a toolbar.
    fn render_strip(
        &self,
        walk: &mut Walk,
        index: usize,
        place: Place,
        line: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(element) = walk.enter(index) else {
            return div().into_any_element();
        };
        let children = self.render_children(walk, element, Parent::Strip, window, cx);
        walk.leave();
        let strip = div()
            .flex_none()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(7.));
        match place {
            Place::Island => strip.pt(px(2.)).px(px(10.)).pb(px(8.)),
            Place::Window => strip.min_h(px(50.)).px(px(14.)).py(px(7.)),
            Place::Dialog => strip.px(px(20.)).pb(px(10.)),
            Place::Settings => strip.pb(px(8.)),
        }
        .when(line, |strip| strip.border_b_1().border_color(ui.divider))
        .children(children)
        .into_any_element()
    }

    /// A strip at the bottom: a state and its buttons, a line over them.
    fn render_foot(
        &self,
        walk: &mut Walk,
        index: usize,
        place: Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(element) = walk.enter(index) else {
            return div().into_any_element();
        };
        let children = self.render_children(walk, element, Parent::Foot, window, cx);
        walk.leave();
        let foot = div()
            .flex_none()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .border_color(ui.divider);
        match place {
            Place::Island => foot.border_t_1().gap(px(8.)).px(px(15.)).py(px(8.)),
            Place::Window => foot
                .border_t_1()
                .gap(px(9.))
                .min_h(px(53.))
                .px(px(22.))
                .py(px(8.)),
            Place::Dialog => foot.border_t_1().gap(px(8.)).px(px(20.)).py(px(12.)),
            Place::Settings => foot.gap(px(8.)).pt(px(8.)),
        }
        .children(self.style_icon(index, 15., ui.text_muted, ui))
        .children(children)
        .into_any_element()
    }

    /// A page to read or to set something up: scrolls, in the middle of its room. One with a text
    /// to write is as tall as its room.
    fn render_page(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let fills = element
            .children
            .iter()
            .any(|&child| self.fills(child as usize));
        let side = if fills { NOTE_SIDE } else { PAGE_SIDE };
        let width = self.style_width(index).unwrap_or(PAGE_WIDTH) + 2. * side;
        let blocks = self.render_children(walk, element, Parent::Block, window, cx);
        let column = div()
            .w_full()
            .max_w(px(width))
            .px(px(side))
            .flex()
            .flex_col()
            .gap(px(PAGE_GAP))
            .map(|column| match fills {
                true => column.h_full().min_h_0().py(px(NOTE_SIDE)),
                false => column.pt(px(PAGE_TOP)).pb(px(PAGE_BOTTOM)),
            })
            .children(blocks);
        let corners = self.window_corners(index, cx);
        let page = div()
            .id(ElementId::NamedInteger("plugin-page".into(), index as u64))
            .size_full()
            .min_h_0()
            .bg(ui.editor)
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right);
        match fills || self.natural_height() {
            true => page,
            false => page.overflow_y_scroll(),
        }
        .child(
            div()
                .w_full()
                .when(fills, |row| row.h_full())
                .flex()
                .justify_center()
                .child(column),
        )
        .into_any_element()
    }

    /// Elements in the middle of their room, over the landscape or not: nothing here yet, a step of
    /// a setup.
    fn render_middle(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        look: Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let width = self.style_width(index).unwrap_or(MIDDLE_WIDTH);
        // Never wider than the room: over it the limit leaves the centering without a width.
        let room = self
            .content_bounds
            .get()
            .map(|room| f32::from(room.size.width));
        let width = room.map_or(width, |room| width.min((room - 2. * MIDDLE_SIDE).max(80.)));
        let blocks: Vec<AnyElement> = element
            .children
            .iter()
            .enumerate()
            .map(|(at, &child)| {
                let text = walk
                    .elements
                    .get(child as usize)
                    .is_some_and(|element| matches!(element.kind, ElementKind::Text(_)));
                let block = self.render_element(walk, child as usize, Parent::Middle, window, cx);
                // What there is to do keeps away from the words over it.
                match at > 0 && !text {
                    true => div().w_full().pt(px(8.)).child(block).into_any_element(),
                    false => block,
                }
            })
            .collect();
        // In an island, under its search or its choice, the words stand near the top.
        let under_strips = self.chrome != Chrome::Window && self.beside_a_strip(index);
        let corners = self.window_corners(index, cx);
        // The view's root takes the whole window; what is inside stands beside a list.
        let surface = match index {
            0 => Surface::Gate,
            _ => Surface::EmptyList,
        };
        let view = (look == Look::Landscape)
            .then(|| landscape_within(surface, corners, window, cx))
            .flatten();
        div()
            .id(ElementId::NamedInteger(
                "plugin-middle".into(),
                index as u64,
            ))
            .relative()
            .size_full()
            .overflow_hidden()
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
            .when(look == Look::Landscape, |room| room.bg(ui.editor))
            .children(view)
            .child(
                div()
                    .relative()
                    .size_full()
                    .p(px(MIDDLE_SIDE))
                    .flex()
                    .flex_col()
                    .map(|room| match under_strips {
                        true => room.pt(px(40.)),
                        false => room.justify_center(),
                    })
                    .child(
                        // The limit is on a block in a column: in a row, or on the flex itself, all of it
                        // is as narrow as a letter once a text in it wraps.
                        middle_column(width, room.is_some()).child(
                            div()
                                .flex()
                                .flex_col()
                                // Narrower than the limit, a block doesn't stretch.
                                .items_center()
                                .gap(px(7.))
                                .children(
                                    self.style_icon(index, 25., ui.text_soft, ui).map(|icon| {
                                        div().w_full().flex().justify_center().child(icon)
                                    }),
                                )
                                .children(blocks),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// A frame around the children, lines between them. One with the icon `warning` or `error` is a
    /// notice.
    fn render_group(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        parent: Parent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let icon = self
            .styles
            .get(&index)
            .and_then(|style| style.icon.as_deref());
        let notice = match icon {
            Some("warning") => Some(ui::NoticeKind::Warning),
            Some("error") => Some(ui::NoticeKind::Error),
            _ => None,
        };
        let rows: Vec<AnyElement> = element
            .children
            .iter()
            .enumerate()
            .map(|(at, &child)| {
                let row = child as usize;
                // A setting and a list have distances of their own.
                let own = matches!(self.look(row), Some(Look::Setting | Look::Navigation))
                    || matches!(
                        walk.elements.get(row).map(|element| &element.kind),
                        Some(ElementKind::Tree(_))
                    );
                div()
                    .w_full()
                    .when(at > 0, |row| row.border_t_1().border_color(ui.divider))
                    .when(!own, |row| row.px(px(14.)).py(px(10.)))
                    .child(self.render_element(walk, row, Parent::Block, window, cx))
                    .into_any_element()
            })
            .collect();
        if let Some(kind) = notice {
            let content = div().flex_1().min_w_0().flex().flex_col().children(rows);
            return ui::notice_with(kind, content, ui)
                .w_full()
                .into_any_element();
        }
        div()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(ui.island_border)
            // On an island its own color wouldn't be seen.
            .bg(match parent.insets() && self.chrome != Chrome::Dialog {
                true => ui.input_background,
                false => ui.island,
            })
            .children(rows)
            .into_any_element()
    }

    /// A line of a group: what it is, and its controls at the right.
    fn render_setting(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let parts: Vec<Div> = element
            .children
            .iter()
            .enumerate()
            .map(|(at, &child)| {
                let part = child as usize;
                if at == 0 {
                    return div().flex_1().min_w_0().child(self.render_element(
                        walk,
                        part,
                        Parent::Block,
                        window,
                        cx,
                    ));
                }
                let field = matches!(
                    walk.elements.get(part).map(|element| &element.kind),
                    Some(ElementKind::TextField(_))
                );
                let width = self.style_width(part).or(field.then_some(FIELD_WIDTH));
                div()
                    .flex_none()
                    .flex()
                    .when_some(width, |part, width| part.w(px(width)))
                    .child(self.render_element(walk, part, Parent::Line, window, cx))
            })
            .collect();
        div()
            .w_full()
            .min_w_0()
            .min_h(px(44.))
            .px(px(14.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(14.))
            .children(self.style_icon(index, 17., ui.text_muted, ui))
            .children(parts)
            .into_any_element()
    }

    /// A framed block to press; one of several to choose from has a mark.
    fn render_card(
        &self,
        walk: &mut Walk,
        element: &Element,
        index: usize,
        chosen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = element.id.clone();
        let choice = chosen || self.beside_a_chosen(walk.elements, index);
        let blocks = self.render_children(walk, element, Parent::Block, window, cx);
        let hover = UiColors::tint(ui.foreground, 0.24);
        div()
            .id(ElementId::Name(format!("plugin-card-{id}").into()))
            .size_full()
            .min_w_0()
            .px(px(11.))
            .py(px(10.))
            .flex()
            .gap(px(8.))
            .rounded(px(RADIUS))
            .border_1()
            .bg(ui.input_background)
            .cursor_pointer()
            .map(|card| match chosen {
                true => card.border_color(ui.accent).shadow(vec![ring(ui)]),
                false => card
                    .border_color(ui.input_border)
                    .hover(move |style| style.border_color(hover)),
            })
            .when(choice, |card| {
                let mark = ElementId::Name(format!("plugin-card-mark-{id}").into());
                card.child(ui::radio(mark, chosen, ui))
            })
            .children(self.style_icon(index, 17., ui.text_muted, ui))
            .child(div().flex_1().min_w_0().flex().flex_col().children(blocks))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.emit(&id, UiEvent::Clicked, cx)
                }),
            )
            .into_any_element()
    }

    /// A strip stands over the part: a search, a choice.
    fn beside_a_strip(&self, index: usize) -> bool {
        self.view.as_ref().is_some_and(|view| {
            view.elements.iter().any(|parent| {
                parent.children.contains(&(index as u32))
                    && parent
                        .children
                        .iter()
                        .any(|&child| self.look(child as usize) == Some(Look::Bar))
            })
        })
    }

    /// One of the cards beside this one is chosen: they are a choice.
    fn beside_a_chosen(&self, elements: &[Element], index: usize) -> bool {
        elements
            .iter()
            .find(|element| element.children.contains(&(index as u32)))
            .is_some_and(|parent| {
                parent
                    .children
                    .iter()
                    .any(|&child| self.look(child as usize) == Some(Look::ChosenCard))
            })
    }
}

/// As wide as `width`; before the room is `known`, not wider than it.
fn middle_column(width: f32, known: bool) -> Div {
    match known {
        true => div().w(px(width)).mx_auto().flex().flex_col(),
        false => div().w_full().max_w(px(width)).mx_auto(),
    }
}

/// A part that goes to the edges of its room.
pub(in crate::ui::view) fn is_whole(look: Look) -> bool {
    matches!(
        look,
        Look::Pane | Look::Page | Look::Middle | Look::Landscape
    )
}

/// The second line of a chosen card's border.
fn ring(ui: UiColors) -> BoxShadow {
    BoxShadow {
        color: ui.accent,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(0.75),
    }
}
