use gpui::{App, SharedString};

use crate::base::model::notification_center::{NotificationGroup, PluginGroups};
use crate::i18n::tr;

impl NotificationGroup {
    /// The built-in groups, in the order of the settings page.
    pub const BUILT_IN: [NotificationGroup; 10] = [
        NotificationGroup::General,
        NotificationGroup::Git,
        NotificationGroup::LanguageServers,
        NotificationGroup::Terminal,
        NotificationGroup::Files,
        NotificationGroup::Editor,
        NotificationGroup::Plugins,
        NotificationGroup::Claude,
        NotificationGroup::Flows,
        NotificationGroup::Updates,
    ];

    /// The key in `settings.json` ("git", "plugin:claude").
    pub fn key(&self) -> SharedString {
        match self {
            NotificationGroup::General => "general".into(),
            NotificationGroup::Git => "git".into(),
            NotificationGroup::LanguageServers => "language-servers".into(),
            NotificationGroup::Terminal => "terminal".into(),
            NotificationGroup::Files => "files".into(),
            NotificationGroup::Editor => "editor".into(),
            NotificationGroup::Plugins => "plugins".into(),
            NotificationGroup::Claude => "claude".into(),
            NotificationGroup::Flows => "flows".into(),
            NotificationGroup::Updates => "updates".into(),
            NotificationGroup::Plugin(id) => format!("plugin:{id}").into(),
        }
    }

    /// The group's name; a plugin's is the title it registered ([`register_group`](crate::base::model::notification_center::implementations::plugin_groups::register_group)), else its id.
    pub fn title_in(&self, cx: &App) -> SharedString {
        match self {
            NotificationGroup::Plugin(_) => cx
                .try_global::<PluginGroups>()
                .and_then(|groups| groups.0.iter().find(|info| &info.group == self))
                .map_or_else(|| self.title(), |info| info.title.clone()),
            _ => self.title(),
        }
    }

    pub fn title(&self) -> SharedString {
        match self {
            NotificationGroup::General => tr("General").into(),
            NotificationGroup::Git => tr("Git").into(),
            NotificationGroup::LanguageServers => tr("Language Servers").into(),
            NotificationGroup::Terminal => tr("Terminal").into(),
            NotificationGroup::Files => tr("Files").into(),
            NotificationGroup::Editor => tr("Editor").into(),
            NotificationGroup::Plugins => tr("Plugins").into(),
            NotificationGroup::Claude => tr("Agents").into(),
            NotificationGroup::Flows => tr("Automations").into(),
            NotificationGroup::Updates => tr("Updates").into(),
            NotificationGroup::Plugin(id) => id.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_keys_are_stable() {
        assert_eq!(
            NotificationGroup::LanguageServers.key().as_ref(),
            "language-servers"
        );
        assert_eq!(
            NotificationGroup::Plugin("claude".into()).key().as_ref(),
            "plugin:claude"
        );
    }
}
