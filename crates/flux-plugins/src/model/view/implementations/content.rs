use std::collections::HashMap;
use std::time::Instant;

use flux_plugin::api::ui::{Element, ElementKind, Look, Style, TreeSpec};

use crate::model::view::{TreeState, came_in};

/// Elements nested deeper are not drawn: a broken view can't take the window down.
pub(crate) const MAX_DEPTH: usize = 32;

/// The looks of a view's elements by their index (API 0.12).
pub(crate) type Styles = HashMap<usize, Style>;

/// The look of the element at `index`.
pub(crate) fn look_at(styles: &Styles, index: usize) -> Option<Look> {
    styles.get(&index)?.look
}

/// Which elements take the height left, or have such an element inside them (by index), following
/// children as drawn: each element once, no deeper than [`MAX_DEPTH`].
pub(crate) fn holds_tree(elements: &[Element], styles: &Styles) -> Vec<bool> {
    // A conversation and a gallery take the remaining height as a tree does; so do the parts of a
    // window (API 0.12).
    holds(elements, |index, kind| {
        matches!(
            kind,
            ElementKind::Tree(_) | ElementKind::Conversation(_) | ElementKind::Gallery(_)
        ) || matches!(
            look_at(styles, index),
            Some(Look::Pane | Look::Page | Look::Middle | Look::Landscape | Look::Paper)
        )
    })
}

/// Which elements have a tree of cards inside them.
pub(crate) fn holds_cards(elements: &[Element]) -> Vec<bool> {
    holds(
        elements,
        |_, kind| matches!(kind, ElementKind::Tree(spec) if spec.cards),
    )
}

/// Which elements stand on a page that scrolls (API 0.12): they are as tall as their content, a
/// tree too. A page with a text to write or a conversation on it doesn't scroll: they take its
/// height.
pub(crate) fn on_scrolled_page(elements: &[Element], styles: &Styles) -> Vec<bool> {
    let filled = holds(elements, |index, kind| {
        matches!(kind, ElementKind::Conversation(_)) || look_at(styles, index) == Some(Look::Paper)
    });
    inside(elements, |index| {
        look_at(styles, index) == Some(Look::Page) && !filled[index]
    })
}

/// Which elements stand over the landscape (API 0.12): the step of a setup, larger than the same in
/// a list.
pub(crate) fn over_landscape(elements: &[Element], styles: &Styles) -> Vec<bool> {
    inside(elements, |index| {
        look_at(styles, index) == Some(Look::Landscape)
    })
}

/// Which elements are in the parts that `part` picks, however deep.
fn inside(elements: &[Element], part: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut out = vec![false; elements.len()];
    let mut left: Vec<u32> = (0..elements.len())
        .filter(|&index| part(index))
        .flat_map(|part| elements[part].children.iter().copied())
        .collect();
    while let Some(index) = left.pop() {
        if let Some(inside) = out.get_mut(index as usize)
            && !std::mem::replace(inside, true)
        {
            left.extend(&elements[index as usize].children);
        }
    }
    out
}

/// The toolbar that goes to the window's header (API 0.12): the root's first one, when everything
/// in it is as small as the header's own button — icons, menus, a state.
pub(crate) fn header_toolbar(elements: &[Element], styles: &Styles) -> Option<usize> {
    let root = elements.first()?;
    if !matches!(root.kind, ElementKind::Column) || look_at(styles, 0).is_some() {
        return None;
    }
    let index = *root.children.first()? as usize;
    let toolbar = elements.get(index)?;
    let small = |child: &u32| {
        let index = *child as usize;
        let look = look_at(styles, index);
        elements
            .get(index)
            .is_none_or(|element| match &element.kind {
                ElementKind::Button(spec) => spec.label.is_none() || look == Some(Look::Menu),
                ElementKind::Text(_) => matches!(look, Some(Look::Status | Look::Note)),
                kind => matches!(kind, ElementKind::Spacer | ElementKind::Divider),
            })
    };
    let fits = matches!(toolbar.kind, ElementKind::Toolbar)
        && !toolbar.children.is_empty()
        && toolbar.children.iter().all(small);
    fits.then_some(index)
}

/// The strips at the top of a window's column, what is between them, the strips at its bottom.
pub(crate) fn strips<'a>(
    elements: &[Element],
    styles: &Styles,
    children: &'a [u32],
) -> (&'a [u32], &'a [u32], &'a [u32]) {
    let top = |child: &&u32| {
        let index = **child as usize;
        let toolbar = |element: &Element| matches!(element.kind, ElementKind::Toolbar);
        look_at(styles, index) == Some(Look::Bar) || elements.get(index).is_some_and(toolbar)
    };
    let bottom = |child: &&u32| look_at(styles, **child as usize) == Some(Look::Footer);
    let (head, rest) = children.split_at(children.iter().take_while(top).count());
    let feet = rest.iter().rev().take_while(bottom).count();
    let (body, foot) = rest.split_at(rest.len() - feet);
    (head, body, foot)
}

/// Which elements have an element that `is` something inside them (or are one).
fn holds(elements: &[Element], is: impl Fn(usize, &ElementKind) -> bool) -> Vec<bool> {
    fn visit(
        elements: &[Element],
        index: usize,
        depth: usize,
        is: &dyn Fn(usize, &ElementKind) -> bool,
        out: &mut Vec<Option<bool>>,
    ) -> bool {
        let Some(element) = elements.get(index) else {
            return false;
        };
        if let Some(known) = out[index] {
            return known;
        }
        if depth > MAX_DEPTH {
            return false;
        }
        // A cycle back here: not a tree on that path.
        out[index] = Some(false);
        let mut holds = is(index, &element.kind);
        for &child in &element.children {
            holds |= visit(elements, child as usize, depth + 1, is, out);
        }
        out[index] = Some(holds);
        holds
    }
    let mut out = vec![None; elements.len()];
    if !elements.is_empty() {
        visit(elements, 0, 0, &is, &mut out);
    }
    out.into_iter()
        .map(|known| known.unwrap_or(false))
        .collect()
}

/// Applies a tree on the UI thread, recording arrivals before the next tree is processed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_tree(
    trees: &mut HashMap<String, TreeState>,
    id: &str,
    spec: &mut TreeSpec,
    look: Option<Look>,
    arrivals: bool,
    columns: &HashMap<String, usize>,
    column: usize,
    now: Instant,
) {
    // The rows move into the tree's state: the stored view stays light.
    let spec = std::mem::replace(
        spec,
        TreeSpec {
            rows: Vec::new(),
            empty_text: spec.empty_text.clone(),
            cards: spec.cards,
            two_line: spec.two_line,
        },
    );
    let filled = trees.contains_key(id);
    let tree = trees.entry(id.to_owned()).or_insert_with(TreeState::new);
    let came = if arrivals && filled {
        let moves = spec.cards.then_some((columns, column));
        came_in(&tree.rows, &spec.rows, moves)
    } else {
        Vec::new()
    };
    tree.update(spec, look);
    tree.arrive(came, now);
    tree.column = column;
}

/// Each card's column (its tree's place among the view's trees), as the last view had it. Runs on the UI thread.
pub(crate) fn card_columns(trees: &HashMap<String, TreeState>) -> HashMap<String, usize> {
    trees
        .values()
        .filter(|tree| tree.cards)
        .flat_map(|tree| tree.rows.iter().map(|row| (row.key.clone(), tree.column)))
        .collect()
}

#[cfg(test)]
mod tests {
    use flux_plugin::api::ui::{ButtonSpec, Span, TextFieldSpec, Tone};

    use super::*;

    fn element(kind: ElementKind, children: &[u32]) -> Element {
        Element {
            id: String::new(),
            kind,
            children: children.to_vec(),
        }
    }

    fn button(label: Option<&str>, icon: Option<&str>) -> Element {
        element(
            ElementKind::Button(ButtonSpec {
                label: label.map(str::to_string),
                icon: icon.map(str::to_string),
                tooltip: None,
                enabled: true,
                primary: false,
                busy: false,
                badge: None,
            }),
            &[],
        )
    }

    fn tree() -> Element {
        element(
            ElementKind::Tree(TreeSpec {
                rows: Vec::new(),
                empty_text: None,
                cards: false,
                two_line: false,
            }),
            &[],
        )
    }

    fn text() -> Element {
        element(
            ElementKind::Text(vec![Span {
                text: "Connected".to_string(),
                tone: Tone::Success,
                bold: false,
                code: false,
                highlight: false,
            }]),
            &[],
        )
    }

    fn lines() -> Element {
        element(
            ElementKind::TextField(TextFieldSpec {
                text: String::new(),
                placeholder: None,
                multiline: true,
                code: false,
                secret: false,
            }),
            &[],
        )
    }

    fn styles(looks: &[(usize, Look)]) -> Styles {
        let style = |&(index, look): &(usize, Look)| {
            let style = Style {
                element: index as u32,
                look: Some(look),
                icon: None,
                width: None,
                keys: None,
            };
            (index, style)
        };
        looks.iter().map(style).collect()
    }

    #[test]
    fn a_page_scrolls_with_its_lists_unless_there_is_a_text_to_write() {
        // A side with a list, a page with one.
        let mut elements = vec![
            element(ElementKind::Row, &[1, 3]),
            element(ElementKind::Column, &[2]),
            tree(),
            element(ElementKind::Column, &[4]),
            tree(),
        ];
        let looks = styles(&[(1, Look::Pane), (3, Look::Page)]);
        assert_eq!(
            on_scrolled_page(&elements, &looks),
            [false, false, false, false, true]
        );
        assert_eq!(holds_tree(&elements, &looks), [true; 5]);
        // The page of a note: its text takes the height the page has.
        elements[4] = lines();
        let looks = styles(&[(1, Look::Pane), (3, Look::Page), (4, Look::Paper)]);
        assert_eq!(on_scrolled_page(&elements, &looks), [false; 5]);
        assert_eq!(holds_tree(&elements, &looks), [true; 5]);
    }

    #[test]
    fn a_toolbar_of_icons_goes_to_the_header() {
        let with = |tool: Element| {
            vec![
                element(ElementKind::Column, &[1, 4]),
                element(ElementKind::Toolbar, &[2, 3]),
                button(None, Some("refresh")),
                tool,
                tree(),
            ]
        };
        let none = Styles::new();
        let icons = with(button(None, Some("add")));
        assert_eq!(header_toolbar(&icons, &none), Some(1));
        // A labelled button isn't as small as the header's own; a menu and a state are.
        let labelled = with(button(Some("Personal"), None));
        assert_eq!(header_toolbar(&labelled, &none), None);
        assert_eq!(
            header_toolbar(&labelled, &styles(&[(3, Look::Menu)])),
            Some(1)
        );
        assert_eq!(header_toolbar(&with(text()), &none), None);
        assert_eq!(
            header_toolbar(&with(text()), &styles(&[(3, Look::Status)])),
            Some(1)
        );
        // Not the first thing of the view: it stays where the plugin put it.
        let mut later = icons;
        later[0].children = vec![4, 1];
        assert_eq!(header_toolbar(&later, &none), None);
        assert_eq!(header_toolbar(&[], &none), None);
    }

    #[test]
    fn strips_stand_at_the_edges() {
        let elements = vec![
            element(ElementKind::Column, &[1, 2, 3, 4]),
            element(ElementKind::Row, &[]),
            tree(),
            element(ElementKind::Row, &[]),
            element(ElementKind::Row, &[]),
        ];
        let children = &elements[0].children;
        let looks = styles(&[(1, Look::Bar), (3, Look::Bar), (4, Look::Footer)]);
        // A strip between other elements stays among them.
        assert_eq!(
            strips(&elements, &looks, children),
            (&[1][..], &[2, 3][..], &[4][..])
        );
        assert_eq!(
            strips(&elements, &Styles::new(), children),
            (&[][..], &[1, 2, 3, 4][..], &[][..])
        );
    }
}
