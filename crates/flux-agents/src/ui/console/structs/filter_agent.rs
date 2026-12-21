use gpui::Action;

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_console, no_json)]
pub(in crate::ui::console) struct FilterAgent(pub(in crate::ui::console) Option<String>);
