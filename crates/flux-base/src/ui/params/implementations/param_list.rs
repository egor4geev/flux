use gpui::prelude::*;
use gpui::{AnyElement, App, IntoElement, SharedString, Window};

use crate::params::{Control, Param};
use crate::theme::Theme;
use crate::ui::params::implementations::cards::{card, column};
use crate::ui::params::{Item, ParamList, ParamRow, Section, Slot};

impl ParamList {
    pub fn new(params: Vec<Param>) -> Self {
        Self {
            params,
            own: Vec::new(),
            wide: Vec::new(),
            after: Vec::new(),
            around: Vec::new(),
        }
    }

    /// The control of the parameter `id`, drawn by the page, beside its name.
    pub fn own(mut self, id: impl Into<SharedString>, control: impl IntoElement) -> Self {
        self.own
            .push((id.into(), control.into_any_element(), false));
        self
    }

    /// The same, under the name over the whole width: cards, a scheme.
    pub fn own_wide(mut self, id: impl Into<SharedString>, control: impl IntoElement) -> Self {
        self.own.push((id.into(), control.into_any_element(), true));
        self
    }

    /// The field of the parameter `id` stands under its name over the whole width: a long text.
    pub fn wide(mut self, id: impl Into<SharedString>) -> Self {
        self.wide.push(id.into());
        self
    }

    /// A row under the parameter `id`, in its card: a [`Line`](crate::ui::params::Line) or the page's own
    /// element. Of several, the first one stands higher.
    pub fn after(mut self, id: impl Into<SharedString>, row: impl Into<Item>) -> Self {
        self.after.push((id.into(), row.into()));
        self
    }

    /// At the right end of a section's heading: a link.
    pub fn side(self, heading: impl Into<SharedString>, side: impl IntoElement) -> Self {
        self.beside(heading, Slot::Side, side)
    }

    /// Between a section's heading and its cards.
    pub fn over(self, heading: impl Into<SharedString>, element: impl IntoElement) -> Self {
        self.beside(heading, Slot::Over, element)
    }

    /// Under a section's cards: a note, a preview, one more card.
    pub fn under(self, heading: impl Into<SharedString>, element: impl IntoElement) -> Self {
        self.beside(heading, Slot::Under, element)
    }

    fn beside(
        mut self,
        heading: impl Into<SharedString>,
        slot: Slot,
        element: impl IntoElement,
    ) -> Self {
        self.around
            .push((heading.into(), slot, element.into_any_element()));
        self
    }
}

/// The parameters by their headings, in the order the headings come first, and by the cards in each:
/// a list of radio buttons is a card of its own.
fn sections(params: Vec<Param>) -> Vec<(SharedString, Vec<Vec<Param>>)> {
    let mut sections: Vec<(SharedString, Vec<Vec<Param>>)> = Vec::new();
    for param in params {
        let at = match sections
            .iter()
            .position(|(heading, _)| *heading == param.heading)
        {
            Some(at) => at,
            None => {
                sections.push((param.heading.clone(), Vec::new()));
                sections.len() - 1
            }
        };
        let cards = &mut sections[at].1;
        let alone = |param: &Param| matches!(param.control, Control::Radio(_));
        match cards.last_mut() {
            Some(card) if !alone(&param) && !card.iter().any(alone) => card.push(param),
            _ => cards.push(vec![param]),
        }
    }
    sections
}

/// Takes out what `wanted` tells, in order.
fn take<T>(from: &mut Vec<T>, wanted: impl Fn(&T) -> bool) -> Vec<T> {
    let (taken, left) = std::mem::take(from).into_iter().partition(wanted);
    *from = left;
    taken
}

impl RenderOnce for ParamList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let Self {
            params,
            mut own,
            wide,
            mut after,
            mut around,
        } = self;
        let mut slot = move |heading: &SharedString, slot: Slot| -> Vec<AnyElement> {
            take(&mut around, |(at, kind, _)| at == heading && *kind == slot)
                .into_iter()
                .map(|(_, _, element)| element)
                .collect()
        };
        column().children(sections(params).into_iter().map(|(heading, cards)| {
            let side = slot(&heading, Slot::Side);
            let over = slot(&heading, Slot::Over);
            let under = slot(&heading, Slot::Under);
            let cards: Vec<_> = cards
                .into_iter()
                .map(|params| {
                    let rows = params.into_iter().flat_map(|param| {
                        let id = param.id.clone();
                        let mut row = ParamRow::new(param);
                        if wide.contains(&id) {
                            row = row.wide();
                        }
                        if let Some((_, control, wide)) = take(&mut own, |(at, ..)| *at == id).pop()
                        {
                            row = row.own(control, wide);
                        }
                        let mut rows = vec![Item::from(row)];
                        rows.extend(
                            take(&mut after, |(at, _)| *at == id)
                                .into_iter()
                                .map(|(_, row)| row),
                        );
                        rows
                    });
                    card(rows, ui)
                })
                .collect();
            side.into_iter()
                .fold(Section::new(heading), Section::side)
                .children(over)
                .children(cards)
                .children(under)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Choice;
    use serde_json::json;

    fn param(id: &'static str, heading: &'static str, control: Control) -> Param {
        Param::new(id, id, control, json!(1), json!(1), |_, _, _| {}).heading(heading)
    }

    #[test]
    fn a_heading_comes_once_and_radio_buttons_have_a_card_of_their_own() {
        let radio = || Control::Radio(vec![Choice::new(1, "One")]);
        let told: Vec<(String, Vec<Vec<String>>)> = sections(vec![
            param("a", "", Control::Switch),
            param("b", "First", Control::Switch),
            param("c", "First", radio()),
            param("d", "First", Control::Switch),
            param("e", "Second", Control::Switch),
            param("f", "First", Control::Switch),
            param("g", "First", radio()),
        ])
        .into_iter()
        .map(|(heading, cards)| {
            let ids = |card: Vec<Param>| card.iter().map(|param| param.id.to_string()).collect();
            (heading.to_string(), cards.into_iter().map(ids).collect())
        })
        .collect();
        let told: Vec<(&str, String)> = told
            .iter()
            .map(|(heading, cards)| {
                let cards: Vec<String> = cards.iter().map(|card| card.join(" ")).collect();
                (heading.as_str(), cards.join(" | "))
            })
            .collect();
        assert_eq!(
            told,
            [
                ("", "a".to_string()),
                ("First", "b | c | d f | g".to_string()),
                ("Second", "e".to_string()),
            ]
        );
    }
}
