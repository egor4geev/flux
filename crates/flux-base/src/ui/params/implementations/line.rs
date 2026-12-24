use gpui::prelude::*;
use gpui::{AnyElement, App, FontWeight, IntoElement, SharedString, Window, div, px};

use crate::theme::Theme;
use crate::ui::params::implementations::param_row::{hint, row};
use crate::ui::params::{Corners, Line, Place};

impl Line {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            strong: false,
            hint: None,
            before: None,
            beside: None,
            control: None,
            place: None,
            corners: Corners::ALL,
        }
    }

    /// The name of a thing (a server, an account), not of a fact: it stands out.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// What it is, under the name: a text or a state in its own color.
    pub fn hint(mut self, hint: impl IntoElement) -> Self {
        self.hint = Some(hint.into_any_element());
        self
    }

    /// Before the name: an icon.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.before = Some(icon.into_any_element());
        self
    }

    /// After the name, on its line: a tag, a quiet detail.
    pub fn beside(mut self, beside: impl IntoElement) -> Self {
        self.beside = Some(beside.into_any_element());
        self
    }

    /// At the right: buttons.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// A link may lead here by `id` ([`lead_to`](crate::ui::params::lead_to)).
    pub fn place(mut self, id: impl Into<SharedString>) -> Self {
        self.place = Some(id.into());
        self
    }
}

impl RenderOnce for Line {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let name = div()
            .when(self.strong, |name| name.font_weight(FontWeight::SEMIBOLD))
            .child(self.label);
        let name: AnyElement = match self.beside {
            Some(beside) => div()
                .flex()
                .items_center()
                .gap_2()
                .child(name.flex_none().max_w_full().truncate())
                .child(div().flex_1().min_w_0().flex().child(beside))
                .into_any_element(),
            None => name.into_any_element(),
        };
        let text = div()
            .child(name)
            .children(self.hint.map(|text| hint(ui).child(text)));
        let place = self.place.map(|id| Place {
            id,
            corners: self.corners,
        });
        row(text, self.control, false, window)
            .children(place)
            .when_some(self.before, |row, before| {
                row.pl(px(42.)).child(
                    div()
                        .absolute()
                        .left(px(14.))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .child(before),
                )
            })
    }
}
