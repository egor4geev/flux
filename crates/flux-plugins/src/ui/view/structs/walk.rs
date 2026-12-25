use std::collections::HashSet;

use flux_plugin::api::ui::Element;

/// A view's elements while they are drawn from the root down: each once, no deeper than
/// [`MAX_DEPTH`](crate::model::view::MAX_DEPTH) — a view with a cycle in it stays harmless.
pub(in crate::ui::view) struct Walk<'a> {
    pub(in crate::ui::view) elements: &'a [Element],
    pub(in crate::ui::view) drawn: HashSet<usize>,
    pub(in crate::ui::view) depth: usize,
}
