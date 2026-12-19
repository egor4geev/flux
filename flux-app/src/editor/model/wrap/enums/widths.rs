use crate::editor::model::wrap::Measure;

/// Where the widths of characters come from: the code font, or fixed ones in the tests.
#[derive(Debug, Clone)]
pub(in crate::editor::model::wrap) enum Widths {
    Font(Box<Measure>),
    #[cfg(test)]
    Fixed,
}
