use crate::api::{MenuLocation, MenuWhen};
use crate::model::manifest::{
    Manifest, ManifestError, RawManifest, RawSetting, SettingKind, check_api_05, check_api_06,
    check_api_07, check_api_08, check_api_09, check_languages, check_relative, is_valid_id, unique,
};

impl RawManifest {
    pub(in crate::model::manifest) fn check(self) -> Result<Manifest, ManifestError> {
        let error = |message: String| Err(ManifestError(message));
        if !is_valid_id(&self.id) {
            return error(format!(
                "id \"{}\": lowercase letters and digits, words joined by \".\" or \"-\"",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return error("name is empty".into());
        }
        if self.version.trim().is_empty() {
            return error("version is empty".into());
        }
        unique("command", self.commands.iter().map(|c| c.id.as_str()))?;
        unique(
            "tool window",
            self.tool_windows.iter().map(|w| w.id.as_str()),
        )?;
        unique(
            "status item",
            self.status_items.iter().map(|s| s.id.as_str()),
        )?;
        unique("setting", self.settings.iter().map(|s| s.key.as_str()))?;
        for menu in &self.menus {
            if !self
                .commands
                .iter()
                .any(|command| command.id == menu.command)
            {
                return error(format!(
                    "menus: the command \"{}\" isn't in [[commands]]",
                    menu.command
                ));
            }
            let fits = match menu.when {
                None => true,
                Some(MenuWhen::Selection) => menu.location == MenuLocation::Editor,
                Some(MenuWhen::File) => menu.location != MenuLocation::Editor,
                Some(MenuWhen::Folder) => menu.location == MenuLocation::Tree,
            };
            if !fits {
                return error(format!(
                    "menus: \"{}\" — `when` doesn't fit the location (selection: editor; file: \
                     tree, tab; folder: tree)",
                    menu.command
                ));
            }
        }
        check_api_05(&self)?;
        check_api_06(&self)?;
        check_api_07(&self)?;
        check_api_08(&self)?;
        check_api_09(&self)?;
        let permissions = self.permissions.check()?;
        let settings = self
            .settings
            .into_iter()
            .map(RawSetting::check)
            .collect::<Result<Vec<_>, _>>()?;
        for setting in &settings {
            if let SettingKind::Button { command, .. } = &setting.kind
                && !self.commands.iter().any(|known| known.id == *command)
            {
                return error(format!(
                    "setting \"{}\": the button's command \"{command}\" isn't in [[commands]]",
                    setting.key
                ));
            }
        }
        let (languages, grammars, language_servers) = check_languages(
            &self.api,
            self.languages,
            self.grammars,
            self.language_servers,
        )?;
        for theme in &self.themes {
            check_relative("themes", &theme.file)?;
        }
        for icons in &self.icon_themes {
            check_relative("icon-themes", &icons.file)?;
        }
        let mut claude_actions = self.claude_actions;
        claude_actions.extend(self.agent_actions);
        Ok(Manifest {
            id: self.id,
            name: self.name,
            version: self.version,
            api: self.api,
            authors: self.authors,
            description: self.description,
            repository: self.repository,
            icon: self.icon,
            wasm: self.wasm,
            permissions,
            notifications: self.notifications.display,
            commands: self.commands,
            tool_windows: self.tool_windows,
            status_items: self.status_items,
            settings,
            menus: self.menus,
            languages,
            grammars,
            language_servers,
            themes: self.themes,
            icon_themes: self.icon_themes,
            service: self.service,
            helpers: self.helpers,
            tools: self.tools,
            claude_actions,
            task_source: self.task_source,
            triggers: self.triggers,
        })
    }
}
