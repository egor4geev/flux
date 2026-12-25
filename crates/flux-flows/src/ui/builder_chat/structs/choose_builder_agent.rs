use gpui::Action;

/// The menu of «Build with Claude ▾»: the agent, by its id, that the next chat is with.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = flows, no_json)]
pub(in crate::ui) struct ChooseBuilderAgent(pub(in crate::ui::builder_chat) String);
