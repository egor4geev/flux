use std::path::Path;
use std::time::SystemTime;

use flux_plugin::api::notifications::{
    Notification as ApiNotification, NotificationKind as ApiKind,
};
use flux_plugin::api::types::CommandSource;
use flux_plugin::api::ui::{ButtonSpec, Element, ElementKind, Span, Tone, View};
use flux_plugin::registry::PluginEntry;
use gpui::App;
use serde_json::{Map, Value};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::{Notification, NotificationKind};
use crate::base::settings;
use crate::i18n::{tr, trf};
use crate::plugins::actions::RunCommand;
use crate::plugins::model::store::{CommandOrigin, RESTART_ELEMENT};

/// The plugin's settings: the manifest's defaults with the user's values over them.
pub(crate) fn settings_values(entry: &PluginEntry, cx: &App) -> Map<String, Value> {
    // A secret, a button, a status line, a heading have no value (API 0.3).
    let mut values: Map<String, Value> = entry
        .manifest
        .settings
        .iter()
        .filter(|setting| setting.kind.has_value())
        .map(|setting| (setting.key.clone(), setting.default.clone()))
        .collect();
    for (key, value) in settings::plugin_values(entry.id(), cx) {
        if entry
            .manifest
            .setting(&key)
            .is_some_and(|setting| setting.kind.has_value())
        {
            values.insert(key, value);
        }
    }
    values
}

/// The name of a window's tab (API 0.5): `<window>/<key>`.
pub(crate) fn tab_name(window: &str, key: &str) -> String {
    format!("{window}/{key}")
}

/// A restored tab whose plugin can't fill it: why, and what to do.
pub(in crate::plugins::model::store) fn unavailable_view(
    title: String,
    detail: Option<String>,
) -> View {
    let span = |text: String, tone: Tone, bold: bool| Span {
        text,
        tone,
        bold,
        code: false,
        highlight: false,
    };
    let mut elements = vec![
        Element {
            id: "flux.unavailable".into(),
            kind: ElementKind::Column,
            children: vec![1],
        },
        Element {
            id: "flux.unavailable.title".into(),
            kind: ElementKind::Text(vec![span(title, Tone::Normal, true)]),
            children: Vec::new(),
        },
    ];
    if let Some(detail) = detail {
        elements[0].children.push(2);
        elements.push(Element {
            id: "flux.unavailable.detail".into(),
            kind: ElementKind::Text(vec![span(detail, Tone::Muted, false)]),
            children: Vec::new(),
        });
    }
    View { elements }
}

pub(in crate::plugins::model::store) fn undeclared(what: &str, id: &str) -> String {
    format!("The {what} \"{id}\" isn't declared in flux-plugin.toml")
}

pub(crate) fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A plugin's notification as the window shows it: in the plugin's group, its actions run the
/// plugin's commands.
pub(in crate::plugins::model::store) fn plugin_notification(
    plugin: &str,
    notification: &ApiNotification,
) -> Notification {
    let kind = match notification.kind {
        ApiKind::Info => NotificationKind::Info,
        ApiKind::Success => NotificationKind::Success,
        ApiKind::Warning => NotificationKind::Warning,
        ApiKind::Error => NotificationKind::Error,
    };
    let mut out = Notification::new(kind, notification.title.clone())
        .group(NotificationGroup::Plugin(plugin.to_string().into()));
    if let Some(body) = &notification.body {
        out = out.body(body.clone());
    }
    for action in &notification.actions {
        out = out.action(
            action.label.clone(),
            RunCommand {
                plugin: plugin.to_string().into(),
                command: action.command.clone().into(),
                origin: Some(CommandOrigin::with_argument(
                    CommandSource::Notification,
                    action.argument.clone(),
                )),
            },
        );
    }
    if notification.sticky {
        out.sticky = true;
    }
    out
}

/// The content of a stopped plugin's tool window: why, and Restart.
/// The declarative files of a plugin under development with their times of change: its manifest
/// and the files it names (queries, grammars, themes, icon sets). A change reloads it.
pub(in crate::plugins::model::store) fn declarative_files(
    entry: &PluginEntry,
) -> Vec<(String, Option<SystemTime>)> {
    let Some(dir) = entry.files.dir() else {
        return Vec::new();
    };
    std::iter::once(flux_plugin::registry::MANIFEST)
        .chain(entry.manifest.named_files())
        .map(|file| {
            let modified = std::fs::metadata(dir.join(file))
                .and_then(|meta| meta.modified())
                .ok();
            (file.to_string(), modified)
        })
        .collect()
}

pub(in crate::plugins::model::store) fn stopped_view(name: &str, error: &str) -> View {
    let span = |text: String, tone: Tone, bold: bool| Span {
        text,
        tone,
        bold,
        code: false,
        highlight: false,
    };
    View {
        elements: vec![
            Element {
                id: "flux.stopped".into(),
                kind: ElementKind::Column,
                children: vec![1, 2, 3],
            },
            Element {
                id: "flux.stopped.title".into(),
                kind: ElementKind::Text(vec![span(
                    trf("Plugin «{0}» stopped", &[&name]),
                    Tone::Normal,
                    true,
                )]),
                children: Vec::new(),
            },
            Element {
                id: "flux.stopped.error".into(),
                kind: ElementKind::Text(vec![span(error.to_string(), Tone::Error, false)]),
                children: Vec::new(),
            },
            Element {
                id: RESTART_ELEMENT.into(),
                kind: ElementKind::Button(ButtonSpec {
                    label: Some(tr("Restart").to_string()),
                    icon: None,
                    tooltip: None,
                    primary: true,
                    enabled: true,
                    busy: false,
                    badge: None,
                }),
                children: Vec::new(),
            },
        ],
    }
}

/// The content of a tool window while its plugin is being built.
pub(in crate::plugins::model::store) fn building_view() -> View {
    View {
        elements: vec![
            Element {
                id: "flux.building".into(),
                kind: ElementKind::Column,
                children: vec![1, 2],
            },
            Element {
                id: "flux.building.text".into(),
                kind: ElementKind::Text(vec![Span {
                    text: tr("Building the plugin…").to_string(),
                    tone: Tone::Muted,
                    bold: false,
                    code: false,
                    highlight: false,
                }]),
                children: Vec::new(),
            },
            Element {
                id: "flux.building.progress".into(),
                kind: ElementKind::Progress(None),
                children: Vec::new(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugins_notification_runs_its_commands() {
        let notification = plugin_notification(
            "flux.todo",
            &ApiNotification {
                kind: ApiKind::Warning,
                title: "Ten TODOs".into(),
                body: Some("in 3 files".into()),
                actions: vec![flux_plugin::api::notifications::Action {
                    label: "Show".into(),
                    command: "show".into(),
                    argument: None,
                }],
                sticky: true,
            },
        );
        assert_eq!(notification.kind, NotificationKind::Warning);
        assert!(notification.sticky);
        assert_eq!(
            notification.group,
            NotificationGroup::Plugin("flux.todo".into())
        );
        let (label, action) = &notification.actions[0];
        assert_eq!(label.as_ref(), "Show");
        assert_eq!(
            action.as_any().downcast_ref::<RunCommand>(),
            Some(&RunCommand {
                plugin: "flux.todo".into(),
                command: "show".into(),
                origin: Some(CommandOrigin::new(CommandSource::Notification)),
            })
        );
    }
}
