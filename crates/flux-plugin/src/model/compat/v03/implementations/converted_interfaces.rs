//! The interfaces whose types changed since 0.3: Claude, the picker and views, converted to the
//! current ones.

use crate::api::bindings::flux::plugin as current;
use crate::api::ui;
use crate::model::compat::v03::bindings::flux::plugin as v3;
use crate::runtime::State;

// --- `claude`: a new session without its id ---

impl v3::claude::Host for State {
    fn new_session(&mut self, spec: v3::claude::SessionSpec) -> Result<(), String> {
        let spec = current::agent::SessionSpec {
            agent: None,
            title: spec.title,
            attachments: spec
                .attachments
                .into_iter()
                .map(|attachment| current::agent::Attachment {
                    label: attachment.label,
                    markdown: attachment.markdown,
                })
                .collect(),
            prompt: spec.prompt,
            send: spec.send,
            plan_mode: spec.plan_mode,
        };
        current::agent::Host::new_session(self, spec).map(drop)
    }
}

// --- `picker`: 0.3 items, without an avatar ---

impl v3::picker::Host for State {
    fn open(&mut self, spec: v3::picker::PickerSpec) -> u64 {
        let spec = current::picker::PickerSpec {
            placeholder: spec.placeholder,
            items: spec.items.into_iter().map(from_v3_item).collect(),
            searchable: spec.searchable,
            live_query: spec.live_query,
            empty_text: spec.empty_text,
            loading: spec.loading,
            anchor: match spec.anchor {
                v3::picker::PickerAnchor::Window => current::picker::PickerAnchor::Window,
                v3::picker::PickerAnchor::StatusItem(item) => {
                    current::picker::PickerAnchor::StatusItem(item)
                }
                v3::picker::PickerAnchor::Element(element) => {
                    current::picker::PickerAnchor::Element(element)
                }
            },
        };
        current::picker::Host::open(self, spec)
    }

    fn update(&mut self, picker: u64, items: Vec<v3::picker::PickerItem>, loading: bool) {
        let items = items.into_iter().map(from_v3_item).collect();
        current::picker::Host::update(self, picker, items, loading)
    }

    fn close(&mut self, picker: u64) {
        current::picker::Host::close(self, picker)
    }
}

fn from_v3_item(item: v3::picker::PickerItem) -> current::picker::PickerItem {
    current::picker::PickerItem {
        key: item.key,
        icon: item.icon,
        label: from_v3_spans(item.label),
        detail: item.detail,
        badge: item.badge,
        group: item.group,
        avatar: None,
    }
}

// --- `ui`: 0.3 calls in, the current ones out ---

impl v3::ui::Host for State {
    fn set_view(&mut self, window: String, view: v3::ui::View) {
        current::ui::Host::set_view(self, window, from_v3_view(view))
    }

    fn show(&mut self, window: String) {
        current::ui::Host::show(self, window)
    }

    fn hide(&mut self, window: String) {
        current::ui::Host::hide(self, window)
    }

    fn set_title(&mut self, window: String, title: String) {
        current::ui::Host::set_title(self, window, title)
    }
}

fn from_v3_view(view: v3::ui::View) -> ui::View {
    ui::View {
        elements: view
            .elements
            .into_iter()
            .map(|element| ui::Element {
                id: element.id,
                kind: from_v3_kind(element.kind),
                children: element.children,
            })
            .collect(),
    }
}

fn from_v3_kind(kind: v3::ui::ElementKind) -> ui::ElementKind {
    use v3::ui::ElementKind as Kind;
    match kind {
        Kind::Column => ui::ElementKind::Column,
        Kind::Row => ui::ElementKind::Row,
        Kind::Toolbar => ui::ElementKind::Toolbar,
        Kind::Text(spans) => ui::ElementKind::Text(from_v3_spans(spans)),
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
            multiline: field.multiline,
            secret: false,
        }),
        Kind::Toggle(toggle) => ui::ElementKind::Toggle(ui::ToggleSpec {
            label: toggle.label,
            on: toggle.on,
            style: match toggle.style {
                v3::ui::ToggleStyle::Switch => ui::ToggleStyle::Switch,
                v3::ui::ToggleStyle::Checkbox => ui::ToggleStyle::Checkbox,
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
                    label: from_v3_spans(row.label),
                    detail: row.detail,
                    badge: row.badge,
                    expanded: row.expanded,
                    subtitle: row.subtitle.map(from_v3_spans),
                    tags: row.tags.into_iter().map(from_v3_badge).collect(),
                    actions: row.actions.into_iter().map(from_v3_action).collect(),
                    avatar: None,
                    badge_tone: None,
                    label_icons: Vec::new(),
                    mention: false,
                })
                .collect(),
            empty_text: tree.empty_text,
            cards: tree.cards,
            two_line: false,
        }),
        Kind::Divider => ui::ElementKind::Divider,
        Kind::Spacer => ui::ElementKind::Spacer,
        Kind::Progress(done) => ui::ElementKind::Progress(done),
        Kind::Badge(badge) => ui::ElementKind::Badge(from_v3_badge(badge)),
        Kind::Properties(properties) => ui::ElementKind::Properties(
            properties
                .into_iter()
                .map(|property| ui::Property {
                    id: property.id,
                    label: property.label,
                    value: from_v3_spans(property.value),
                    editable: property.editable,
                })
                .collect(),
        ),
    }
}

fn from_v3_tone(tone: v3::ui::Tone) -> ui::Tone {
    use v3::ui::Tone;
    match tone {
        Tone::Normal => ui::Tone::Normal,
        Tone::Muted => ui::Tone::Muted,
        Tone::Dim => ui::Tone::Dim,
        Tone::Accent => ui::Tone::Accent,
        Tone::Success => ui::Tone::Success,
        Tone::Warning => ui::Tone::Warning,
        Tone::Error => ui::Tone::Error,
    }
}

fn from_v3_spans(spans: Vec<v3::ui::Span>) -> Vec<ui::Span> {
    spans
        .into_iter()
        .map(|span| ui::Span {
            text: span.text,
            tone: from_v3_tone(span.tone),
            bold: span.bold,
            code: span.code,
            highlight: span.highlight,
        })
        .collect()
}

fn from_v3_badge(badge: v3::ui::BadgeSpec) -> ui::BadgeSpec {
    ui::BadgeSpec {
        text: badge.text,
        tone: from_v3_tone(badge.tone),
        menu: badge.menu,
    }
}

fn from_v3_action(action: v3::ui::RowAction) -> ui::RowAction {
    ui::RowAction {
        id: action.id,
        label: action.label,
        icon: action.icon,
        tooltip: action.tooltip,
        primary: action.primary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_0_3_view_is_a_view_of_today() {
        let span = |text: &str| v3::ui::Span {
            text: text.into(),
            tone: v3::ui::Tone::Accent,
            bold: false,
            code: false,
            highlight: false,
        };
        let old = v3::ui::View {
            elements: vec![
                v3::ui::Element {
                    id: "board".into(),
                    kind: v3::ui::ElementKind::Tree(v3::ui::TreeSpec {
                        rows: vec![v3::ui::TreeRow {
                            key: "TRACK-1".into(),
                            parent: None,
                            icon: Some("bug".into()),
                            label: vec![span("Fix")],
                            detail: None,
                            badge: Some("3".into()),
                            expanded: false,
                            subtitle: Some(vec![span("In progress")]),
                            tags: vec![v3::ui::BadgeSpec {
                                text: "high".into(),
                                tone: v3::ui::Tone::Warning,
                                menu: false,
                            }],
                            actions: vec![v3::ui::RowAction {
                                id: "take".into(),
                                label: Some("Take".into()),
                                icon: None,
                                tooltip: None,
                                primary: true,
                            }],
                        }],
                        empty_text: None,
                        cards: true,
                    }),
                    children: Vec::new(),
                },
                v3::ui::Element {
                    id: "props".into(),
                    kind: v3::ui::ElementKind::Properties(vec![v3::ui::Property {
                        id: "status".into(),
                        label: "Status".into(),
                        value: vec![span("Open")],
                        editable: true,
                    }]),
                    children: Vec::new(),
                },
            ],
        };
        let view = from_v3_view(old);
        match &view.elements[0].kind {
            ui::ElementKind::Tree(tree) => {
                assert!(tree.cards);
                assert!(!tree.two_line);
                let row = &tree.rows[0];
                assert_eq!(row.subtitle.as_ref().unwrap()[0].tone, ui::Tone::Accent);
                assert_eq!(row.tags[0].tone, ui::Tone::Warning);
                assert_eq!(row.actions[0].id, "take");
                assert!(row.avatar.is_none() && row.label_icons.is_empty() && !row.mention);
            }
            other => panic!("expected a tree, got {other:?}"),
        }
        match &view.elements[1].kind {
            ui::ElementKind::Properties(properties) => assert!(properties[0].editable),
            other => panic!("expected properties, got {other:?}"),
        }
    }
}
