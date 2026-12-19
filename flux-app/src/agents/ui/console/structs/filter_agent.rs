use gpui::Action;

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_console, no_json)]
pub(in crate::agents::ui::console) struct FilterAgent(
    pub(in crate::agents::ui::console) Option<String>,
);
