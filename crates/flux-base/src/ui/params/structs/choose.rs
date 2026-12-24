use gpui::Action;

/// A choice of a parameter's menu, by its number.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = params, no_json)]
pub(in crate::ui::params) struct Choose(pub(in crate::ui::params) usize);
