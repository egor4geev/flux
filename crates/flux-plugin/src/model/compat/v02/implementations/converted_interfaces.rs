//! The interfaces whose types changed since 0.2: notifications and views, converted to the current
//! ones.

use crate::api::bindings::flux::plugin as current;
use crate::api::{notifications, ui};
use crate::model::compat::v02::bindings::flux::plugin as v2;
use crate::runtime::State;

// --- The interfaces that changed: 0.2 calls in, the current ones out ---

impl v2::notifications::Host for State {
    fn notify(&mut self, notification: v2::notifications::Notification) -> u64 {
        current::notifications::Host::notify(self, from_v2_notification(notification))
    }

    fn update(&mut self, id: u64, notification: v2::notifications::Notification) {
        current::notifications::Host::update(self, id, from_v2_notification(notification))
    }

    fn set_progress(&mut self, id: u64, value: Option<v2::notifications::Progress>) {
        let value = value.map(|progress| match progress {
            v2::notifications::Progress::Indeterminate => notifications::Progress::Indeterminate,
            v2::notifications::Progress::Fraction(done) => notifications::Progress::Fraction(done),
        });
        current::notifications::Host::set_progress(self, id, value)
    }

    fn expire(&mut self, id: u64) {
        current::notifications::Host::expire(self, id)
    }

    fn remove(&mut self, id: u64) {
        current::notifications::Host::remove(self, id)
    }
}

fn from_v2_notification(
    notification: v2::notifications::Notification,
) -> notifications::Notification {
    use v2::notifications::NotificationKind as Kind;
    notifications::Notification {
        kind: match notification.kind {
            Kind::Info => notifications::NotificationKind::Info,
            Kind::Success => notifications::NotificationKind::Success,
            Kind::Warning => notifications::NotificationKind::Warning,
            Kind::Error => notifications::NotificationKind::Error,
        },
        title: notification.title,
        body: notification.body,
        actions: notification
            .actions
            .into_iter()
            .map(|action| notifications::Action {
                label: action.label,
                command: action.command,
                argument: None,
            })
            .collect(),
        sticky: notification.sticky,
    }
}

impl v2::ui::Host for State {
    fn set_view(&mut self, window: String, view: v2::ui::View) {
        current::ui::Host::set_view(self, window, from_v2_view(view))
    }

    fn show(&mut self, window: String) {
        current::ui::Host::show(self, window)
    }

    fn hide(&mut self, window: String) {
        current::ui::Host::hide(self, window)
    }
}

fn from_v2_view(view: v2::ui::View) -> ui::View {
    ui::View {
        elements: view
            .elements
            .into_iter()
            .map(|element| ui::Element {
                id: element.id,
                kind: from_v2_kind(element.kind),
                children: element.children,
            })
            .collect(),
    }
}

fn from_v2_kind(kind: v2::ui::ElementKind) -> ui::ElementKind {
    use v2::ui::ElementKind as Kind;
    match kind {
        Kind::Column => ui::ElementKind::Column,
        Kind::Row => ui::ElementKind::Row,
        Kind::Toolbar => ui::ElementKind::Toolbar,
        Kind::Text(spans) => ui::ElementKind::Text(from_v2_spans(spans)),
        Kind::Markdown(text) => ui::ElementKind::Markdown(text),
        Kind::Button(button) => ui::ElementKind::Button(ui::ButtonSpec {
            label: button.label,
            icon: button.icon,
            tooltip: button.tooltip,
            primary: button.primary,
            enabled: button.enabled,
            busy: false,
            badge: None,
        }),
        Kind::TextField(field) => ui::ElementKind::TextField(ui::TextFieldSpec {
            text: field.text,
            placeholder: field.placeholder,
            code: field.code,
            multiline: false,
            secret: false,
        }),
        Kind::Toggle(toggle) => ui::ElementKind::Toggle(ui::ToggleSpec {
            label: toggle.label,
            on: toggle.on,
            style: match toggle.style {
                v2::ui::ToggleStyle::Switch => ui::ToggleStyle::Switch,
                v2::ui::ToggleStyle::Checkbox => ui::ToggleStyle::Checkbox,
            },
        }),
        Kind::Tree(tree) => ui::ElementKind::Tree(ui::TreeSpec {
            rows: tree
                .rows
                .into_iter()
                .map(|row| ui::TreeRow {
                    key: row.key,
                    parent: row.parent,
                    icon: row.icon,
                    label: from_v2_spans(row.label),
                    detail: row.detail,
                    badge: row.badge,
                    expanded: row.expanded,
                    subtitle: None,
                    tags: Vec::new(),
                    actions: Vec::new(),
                    avatar: None,
                    badge_tone: None,
                    label_icons: Vec::new(),
                    mention: false,
                })
                .collect(),
            empty_text: tree.empty_text,
            cards: false,
            two_line: false,
        }),
        Kind::Divider => ui::ElementKind::Divider,
        Kind::Spacer => ui::ElementKind::Spacer,
        Kind::Progress(done) => ui::ElementKind::Progress(done),
    }
}

fn from_v2_spans(spans: Vec<v2::ui::Span>) -> Vec<ui::Span> {
    use v2::ui::Tone;
    spans
        .into_iter()
        .map(|span| ui::Span {
            text: span.text,
            tone: match span.tone {
                Tone::Normal => ui::Tone::Normal,
                Tone::Muted => ui::Tone::Muted,
                Tone::Dim => ui::Tone::Dim,
                Tone::Accent => ui::Tone::Accent,
                Tone::Success => ui::Tone::Success,
                Tone::Warning => ui::Tone::Warning,
                Tone::Error => ui::Tone::Error,
            },
            bold: span.bold,
            code: span.code,
            highlight: span.highlight,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_view_is_a_view_of_today() {
        let old = v2::ui::View {
            elements: vec![
                v2::ui::Element {
                    id: "root".into(),
                    kind: v2::ui::ElementKind::Column,
                    children: vec![1, 2],
                },
                v2::ui::Element {
                    id: "query".into(),
                    kind: v2::ui::ElementKind::TextField(v2::ui::TextFieldSpec {
                        text: "x".into(),
                        placeholder: Some("Find".into()),
                        code: true,
                    }),
                    children: Vec::new(),
                },
                v2::ui::Element {
                    id: "rows".into(),
                    kind: v2::ui::ElementKind::Tree(v2::ui::TreeSpec {
                        rows: vec![v2::ui::TreeRow {
                            key: "a".into(),
                            parent: None,
                            icon: None,
                            label: vec![v2::ui::Span {
                                text: "A".into(),
                                tone: v2::ui::Tone::Warning,
                                bold: true,
                                code: false,
                                highlight: false,
                            }],
                            detail: Some("1".into()),
                            badge: None,
                            expanded: true,
                        }],
                        empty_text: None,
                    }),
                    children: Vec::new(),
                },
            ],
        };
        let view = from_v2_view(old);
        assert_eq!(view.elements[0].children, vec![1, 2]);
        assert_eq!(
            view.elements[1].kind,
            ui::ElementKind::TextField(ui::TextFieldSpec {
                text: "x".into(),
                placeholder: Some("Find".into()),
                code: true,
                multiline: false,
                secret: false,
            })
        );
        match &view.elements[2].kind {
            ui::ElementKind::Tree(tree) => {
                assert_eq!(tree.rows[0].label[0].tone, ui::Tone::Warning);
                assert_eq!(tree.rows[0].detail.as_deref(), Some("1"));
            }
            other => panic!("expected a tree, got {other:?}"),
        }
    }
}
