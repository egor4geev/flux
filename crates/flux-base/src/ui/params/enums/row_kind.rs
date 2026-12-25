use std::rc::Rc;

use gpui::{App, Window};

use crate::params::Query;

/// Where a parameter's row is.
#[derive(Clone, Default)]
pub(in crate::ui::params) enum RowKind {
    /// On its page.
    #[default]
    Page,
    /// Among the found ones: the found words are marked, the name leads to the page.
    Found { query: Query, go: Go },
    /// Among the changed ones: the default is told, the name leads to the page.
    Changed { go: Go },
}

/// Goes to the parameter's place on its page.
pub(in crate::ui::params) type Go = Rc<dyn Fn(&mut Window, &mut App)>;
