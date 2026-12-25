//! A branch's submenu: beside the popup, level with the branch, or in the popup's place.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, Pixels, Window, div,
    px,
};

use crate::model::branches::popup::{Row, SubItem};
use crate::ui::branches::popup::implementations::measures::{
    HEADER_HEIGHT, SUBMENU_GAP, SUBMENU_MAX_WIDTH, SUBMENU_MIN_WIDTH, SUBMENU_PADDING,
    submenu_room, submenu_top,
};
use crate::ui::branches::popup::{BranchesPopup, Side, Submenu};
use flux_base::components::{self as ui, GAP, RADIUS_XS};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::motion;
use flux_base::theme::{Theme, UiColors};

/// A separator's height, with its margins.
const DIVIDER: f32 = 9.;

/// A label with more characters may not fit in a submenu.
const LONG_LABEL: usize = 44;

impl Submenu {
    /// How tall its items are, one line each.
    fn height(&self, row: f32) -> f32 {
        let heights = self.items.iter().map(|item| match item {
            Some(_) => row,
            None => DIVIDER,
        });
        heights.sum::<f32>() + 2. * SUBMENU_PADDING
    }
}

impl BranchesPopup {
    /// The least height of the popover: a submenu in its place fits in it.
    pub(in crate::ui::branches::popup) fn least_height(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Pixels {
        match &self.submenu {
            Some(submenu) if self.side(window) == Side::Over => {
                let wanted = px(HEADER_HEIGHT + 1. + submenu.height(ui::metrics(cx).row));
                wanted.min(window.viewport_size().height - self.anchor.y - px(GAP))
            }
            _ => px(0.),
        }
    }

    /// The submenu that takes the popup's place, with the branch and a way back on top.
    pub(in crate::ui::branches::popup) fn render_submenu_over(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let submenu = self.submenu.as_ref()?;
        if self.side(window) != Side::Over {
            return None;
        }
        let ui = Theme::ui(cx);
        let name = self
            .rows
            .get(submenu.row)
            .and_then(Row::branch)?
            .name
            .clone();
        let caption = div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .border_b_1()
            .border_color(ui.divider)
            .child(
                ui::icon_button("branch-submenu-back", IconName::ChevronLeft, ui)
                    .tooltip(ui::tooltip(tr("Back"), Some("←".into())))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.submenu = None;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("branch-submenu-name")
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .tooltip(ui::tooltip(name.clone(), None))
                    .child(name),
            );
        let over = ui::popover(ui)
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .child(caption)
            .child(
                div()
                    .id("branch-submenu")
                    .track_scroll(&submenu.scroll)
                    .flex_1()
                    .min_h_0()
                    .p(px(SUBMENU_PADDING))
                    .overflow_y_scroll()
                    .children(self.render_items(submenu, ui, cx)),
            );
        Some(motion::Appear::fade().apply(("branch-submenu-over", submenu.row), over))
    }

    /// The submenu beside the popup.
    pub(in crate::ui::branches::popup) fn render_submenu_beside(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let submenu = self.submenu.as_ref()?;
        if self.side(window) != Side::Right {
            return None;
        }
        let ui = Theme::ui(cx);
        let viewport = window.viewport_size();
        let popup = self.placement.popup.get();
        let list = self.placement.list.get();
        let widest = popup.map_or(px(SUBMENU_MAX_WIDTH), |popup| {
            submenu_room(popup.right(), viewport).min(px(SUBMENU_MAX_WIDTH))
        });
        // The window's bottom, from the popup's top: the two together stay inside the window, or
        // its edge would push them.
        let room = popup.map_or(viewport.height, |popup| {
            viewport.height - popup.top() - px(GAP + 1.)
        });
        let panel = flux_base::popup::panel(ui)
            .id("branch-submenu")
            .on_hover(cx.listener(|this, hovered: &bool, _, _| this.hover_submenu(*hovered)))
            .min_w(px(SUBMENU_MIN_WIDTH))
            .max_w(widest)
            // A click inside doesn't reach the list behind it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .child(
                div()
                    .id("branch-submenu-items")
                    .track_scroll(&submenu.scroll)
                    .max_h(room - px(2.))
                    .overflow_y_scroll()
                    .p(px(SUBMENU_PADDING))
                    .flex()
                    .flex_col()
                    .children(self.render_items(submenu, ui, cx)),
            );
        // Its size as it is laid out: the frame it opens it is measured unseen, taking no input;
        // the next one it grows right where it stays.
        let row = submenu.row;
        let placement = self.placement.clone();
        let measured = div().on_children_prepainted(move |children, _, _| {
            if let Some(bounds) = children.first() {
                placement.submenu.set(Some((row, bounds.size)));
            }
        });
        let size = self.placement.submenu.get();
        let size = size
            .filter(|(drawn, _)| *drawn == row)
            .map(|(_, size)| size);
        let (Some(size), Some(popup), Some(list)) = (size, popup, list) else {
            window.request_animation_frame();
            let unseen = measured.absolute().top_0().left_0().invisible();
            return Some(motion::inert(unseen.child(panel)).into_any_element());
        };
        let scrolled = self.scroll.0.borrow().base_handle.offset().y;
        let row_top = list.top() - popup.top() + px(row as f32 * ui::metrics(cx).row) + scrolled;
        // It grows out of its row's edge (its top corner, level with the row); another row's
        // submenu grows anew.
        let panel =
            motion::Appear::pop((0., 0.)).apply(("branch-submenu-pop", row), measured.child(panel));
        Some(
            div()
                .flex_none()
                .ml(px(SUBMENU_GAP))
                .mt(submenu_top(row_top, size.height, room))
                .child(panel)
                .into_any_element(),
        )
    }

    fn render_items(
        &self,
        submenu: &Submenu,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let items = submenu.items.iter().enumerate();
        items
            .map(|(index, item)| match item {
                None => ui::divider(ui)
                    .flex_none()
                    .mx_1p5()
                    .my_1()
                    .into_any_element(),
                Some(item) => {
                    self.render_item(index, item, submenu.selected == Some(index), ui, cx)
                }
            })
            .collect()
    }

    fn render_item(
        &self,
        index: usize,
        item: &SubItem,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // What the item doesn't show whole: names it cut itself, or a label wider than the submenu.
        let long = item.label.chars().count() > LONG_LABEL;
        let whole = item.whole.clone().or(long.then(|| item.label.clone()));
        div()
            .id(("branch-action", index))
            .flex_none()
            .h(px(ui::metrics(cx).row))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(RADIUS_XS + 1.))
            .cursor_pointer()
            .text_color(if item.danger { ui.error } else { ui.foreground })
            .map(|row| match selected {
                true => row.bg(ui.list_selected),
                false => row.hover(move |style| style.bg(ui.hover)),
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.run_item(index, window, cx)
                }),
            )
            .whitespace_nowrap()
            .when_some(whole, |row, whole| row.tooltip(ui::tooltip(whole, None)))
            .child(div().min_w_0().truncate().child(item.label.clone()))
            .into_any_element()
    }
}
