use gpui::SharedString;

use crate::model::params::Choice;

/// How a parameter is changed. The value each one takes and gives is in brackets.
#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// On or off (a boolean).
    Switch,
    /// A few short choices side by side (the value of one).
    Segments(Vec<Choice>),
    /// The choice made, the others in a menu (the value of one).
    Select(Vec<Choice>),
    /// A line per choice, with what it means (the value of one).
    Radio(Vec<Choice>),
    /// Less and more around the choice made, all of them in a menu (the value of one).
    Stepper(Vec<Choice>),
    /// A line of text (a string).
    Text {
        placeholder: SharedString,
        code: bool,
    },
    /// A whole number within the limits, both included (a number).
    Number {
        min: i64,
        max: i64,
        unit: SharedString,
    },
    /// Several lines of text (a string).
    Area {
        placeholder: SharedString,
        code: bool,
    },
    /// Strings added and removed one by one (an array of strings).
    List { placeholder: SharedString },
    /// What must not be shown (whether there is one, a boolean; the new one, a string): the parameter
    /// has no default, and the search never sees it.
    Secret,
    /// The page draws it (swatches, cards, a scheme). Among the found and the changed parameters it is
    /// a menu of its choices; without choices, a way to its page.
    Own(Vec<Choice>),
}
