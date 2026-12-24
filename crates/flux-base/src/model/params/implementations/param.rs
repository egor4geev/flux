use std::rc::Rc;

use gpui::{App, SharedString, Window};
use serde_json::Value;

use crate::i18n::trf;
use crate::model::params::implementations::values::{in_words, same};
use crate::model::params::{Control, Param, Query};

impl Param {
    /// A parameter with the value it has now and the one it has out of the box; `set` saves a new
    /// value and applies it.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        control: Control,
        value: impl Into<Value>,
        default: impl Into<Value>,
        set: impl Fn(&Value, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            heading: SharedString::default(),
            label: label.into(),
            hint: SharedString::default(),
            words: SharedString::default(),
            control,
            value: value.into(),
            default: Some(default.into()),
            enabled: true,
            set: Rc::new(set),
            check: None,
        }
    }

    /// Something turned on and off.
    pub fn switch(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on: bool,
        default: bool,
        set: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::new(
            id,
            label,
            Control::Switch,
            on,
            default,
            move |value, window, cx| {
                if let Some(on) = value.as_bool() {
                    set(on, window, cx);
                }
            },
        )
    }

    /// What must not be shown: whether there is one is all the interface knows. `None` forgets it.
    pub fn secret(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kept: bool,
        set: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        let mut param = Self::new(
            id,
            label,
            Control::Secret,
            kept,
            false,
            move |value, window, cx| set(value.as_str(), window, cx),
        );
        param.default = None;
        param
    }

    /// The heading it stands under on its page.
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = heading.into();
        self
    }

    /// What it does, in a sentence or two.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = hint.into();
        self
    }

    /// More words the search finds it by.
    pub fn words(mut self, words: impl Into<SharedString>) -> Self {
        self.words = words.into();
        self
    }

    /// Whether it can be changed now.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Values the user may type but that can't be saved: `check` says what is wrong with one. The row
    /// shows it and keeps what was typed.
    pub fn check(mut self, check: impl Fn(&Value) -> Option<SharedString> + 'static) -> Self {
        self.check = Some(Rc::new(check));
        self
    }

    /// Why the value can't be saved; `None` — it can.
    pub fn error(&self, value: &Value) -> Option<SharedString> {
        if let Control::Number { min, max, .. } = &self.control
            && !value.as_i64().is_some_and(|n| (*min..=*max).contains(&n))
        {
            return Some(trf("A whole number from {0} to {1}", &[min, max]).into());
        }
        self.check.as_ref().and_then(|check| check(value))
    }

    /// It differs from what it is out of the box.
    pub fn changed(&self) -> bool {
        self.default
            .as_ref()
            .is_some_and(|default| !same(default, &self.value))
    }

    /// The new value, saved and applied; the same one changes nothing.
    pub fn set(&self, value: &Value, window: &mut Window, cx: &mut App) {
        if !same(value, &self.value) || self.control == Control::Secret {
            (self.set)(value, window, cx);
        }
    }

    /// Back to what it is out of the box.
    pub fn reset(&self, window: &mut Window, cx: &mut App) {
        if let Some(default) = &self.default {
            self.set(default, window, cx);
        }
    }

    /// The default as the user knows it, for "Default: …".
    pub fn default_in_words(&self) -> Option<String> {
        Some(in_words(&self.control, self.default.as_ref()?))
    }

    /// The value as the user knows it.
    pub fn value_in_words(&self) -> String {
        in_words(&self.control, &self.value)
    }

    /// How well it answers the query ([`Query::score`]); `path` — its page's. What the user typed into
    /// it doesn't take part: only its name, its hint, its words and its choices.
    pub fn score(&self, query: &Query, path: &str) -> u8 {
        let mut more = vec![path, self.heading.as_ref(), self.words.as_ref()];
        for choice in self.control.choices() {
            more.push(&choice.label);
            more.push(&choice.detail);
        }
        query.score(&self.label, &self.hint, &more)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::params::Choice;
    use serde_json::json;

    fn param(control: Control, value: Value, default: Value) -> Param {
        Param::new("test", "Test", control, value, default, |_, _, _| {})
    }

    fn sizes() -> Control {
        Control::Stepper(vec![Choice::new(1., "100 %"), Choice::new(1.25, "125 %")])
    }

    #[test]
    fn only_another_value_counts_as_changed() {
        assert!(!param(Control::Switch, json!(true), json!(true)).changed());
        assert!(param(Control::Switch, json!(false), json!(true)).changed());
        // The number read back from the file is the one that was set.
        assert!(!param(sizes(), json!(1), json!(1.0)).changed());
        assert!(!param(sizes(), json!(f64::from(0.9_f32)), json!(0.9)).changed());
        assert!(param(sizes(), json!(1.25), json!(1)).changed());
        let list = Control::List {
            placeholder: "*.md".into(),
        };
        assert!(!param(list.clone(), json!(["a", "b"]), json!(["a", "b"])).changed());
        assert!(param(list, json!(["b", "a"]), json!(["a", "b"])).changed());
        // Nothing of its own out of the box: the theme's.
        assert!(!param(Control::Own(Vec::new()), Value::Null, Value::Null).changed());
        assert!(param(Control::Own(Vec::new()), json!("Carbon"), Value::Null).changed());
    }

    #[test]
    fn a_secret_is_never_changed_nor_told() {
        let secret = Param::secret("token", "Token", true, |_, _, _| {});
        assert!(!secret.changed());
        assert_eq!(secret.default_in_words(), None);
        assert_eq!(secret.value, json!(true));
    }

    #[test]
    fn a_wrong_value_is_told_before_it_is_saved() {
        let number = Control::Number {
            min: 1,
            max: 8,
            unit: SharedString::default(),
        };
        let number = param(number, json!(4), json!(4));
        assert!(number.error(&json!(8)).is_none());
        for wrong in [json!(0), json!(9), json!("four"), json!(1.5)] {
            assert!(number.error(&wrong).is_some(), "{wrong}");
        }
        let text = Control::Text {
            placeholder: SharedString::default(),
            code: false,
        };
        let text = param(text, json!(""), json!(""));
        assert!(text.error(&json!("anything")).is_none());
        let checked = text.check(|value| (value == "").then(|| "Empty".into()));
        assert_eq!(checked.error(&json!("")), Some("Empty".into()));
        assert!(checked.error(&json!("x")).is_none());
    }

    #[test]
    fn a_default_is_told_in_words() {
        let told = |control, default| param(control, Value::Null, default).default_in_words();
        assert_eq!(told(Control::Switch, json!(true)).as_deref(), Some("on"));
        assert_eq!(told(sizes(), json!(1)).as_deref(), Some("100 %"));
        // Not among the choices any more: as it is.
        assert_eq!(told(sizes(), json!(2)).as_deref(), Some("2"));
        let number = Control::Number {
            min: 0,
            max: 8,
            unit: "px".into(),
        };
        assert_eq!(told(number, json!(4)).as_deref(), Some("4 px"));
        let list = Control::List {
            placeholder: SharedString::default(),
        };
        assert_eq!(
            told(list.clone(), json!(["RU", "BY"])).as_deref(),
            Some("RU, BY")
        );
        assert_eq!(told(list, json!([])).as_deref(), Some("empty"));
    }
}
