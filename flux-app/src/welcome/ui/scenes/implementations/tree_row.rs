use gpui::Hsla;

use crate::welcome::ui::scenes::TreeRow;

impl<'a> TreeRow<'a> {
    pub fn file(depth: usize, name: &'a str) -> Self {
        Self {
            depth,
            name,
            folder: None,
            selected: false,
            color: None,
        }
    }

    pub fn folder(depth: usize, name: &'a str, open: bool) -> Self {
        Self {
            folder: Some(open),
            ..Self::file(depth, name)
        }
    }

    pub fn selected(self) -> Self {
        Self {
            selected: true,
            ..self
        }
    }

    pub fn colored(self, color: Hsla) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }
}
