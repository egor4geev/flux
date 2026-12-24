use std::rc::Rc;

use gpui::{App, SharedString, Window};
use serde_json::Value;

use crate::model::params::Control;

/// A setting as the interface shows it: a row of its page, a hit of the search, one of the changed.
#[derive(Clone)]
pub struct Param {
    /// Its path in `settings.json` ("appearance.density"): stable, links lead to it.
    pub id: SharedString,
    /// The heading it stands under on its page, in the interface language; empty — none.
    pub heading: SharedString,
    pub label: SharedString,
    /// What it does, in a sentence or two; may be empty.
    pub hint: SharedString,
    /// More words the search finds it by, in the interface language and in English.
    pub words: SharedString,
    pub control: Control,
    pub value: Value,
    /// What it is out of the box; `None` — there is nothing to go back to, and it never counts as
    /// changed.
    pub default: Option<Value>,
    /// Off, the row is dimmed and its control doesn't answer; `hint` says why.
    pub enabled: bool,
    pub(in crate::model::params) set: Setter,
}

/// Saves the new value and applies it.
pub(in crate::model::params) type Setter = Rc<dyn Fn(&Value, &mut Window, &mut App)>;
