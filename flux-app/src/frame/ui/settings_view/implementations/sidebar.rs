//! The sidebar: the sections, the plugins' pages under Plugins, the gliding selection.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, SharedString, div, px, svg};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::Theme;
use crate::frame::model::settings_view::{Section, sidebar_row};
use crate::frame::ui::settings_view::SettingsView;
use crate::i18n::tr;
use crate::plugins::PluginStatus;

const SIDEBAR_WIDTH: f32 = 180.;

/// The sidebar's rows: their height, the gap between them and the sidebar's padding — the selection
/// glides to the place they make. The rows never shrink: when they don't fit, the sidebar scrolls.
const SIDEBAR_ROW_HEIGHT: f32 = 30.;

const SIDEBAR_ROW_GAP: f32 = 2.;

const SIDEBAR_PADDING: f32 = 8.;

impl SettingsView {
    /// The plugins with a page under Plugins: on, and with settings in the manifest.
    pub(super) fn plugin_pages_listed(&self, cx: &App) -> Vec<SharedString> {
        self.plugins
            .read(cx)
            .plugins()
            .iter()
            .filter(|plugin| plugin.entry.manifest.has_settings_page())
            .filter(|plugin| {
                !matches!(
                    plugin.status,
                    PluginStatus::Disabled | PluginStatus::Unavailable(_)
                )
            })
            .map(|plugin| SharedString::from(plugin.id().to_string()))
            .collect()
    }

    /// The open section's row among the sidebar's: the Appearance heading, its pages, the
    /// built-in sections, the plugins' pages, About.
    pub(super) fn sidebar_row(&self, cx: &App) -> Option<usize> {
        let plugin_pages = self.plugin_pages_listed(cx);
        sidebar_row(
            &self.section,
            &Section::APPEARANCE,
            &Section::BUILT_IN,
            &plugin_pages,
        )
    }

    /// The list of sections on the left; the open one is highlighted. The plugins' pages are
    /// indented under Plugins, as the settings tree of JetBrains IDEs, each with the plugin's icon.
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let store = self.plugins.read(cx);
        let plugin_pages: Vec<(Section, SharedString, Option<SharedString>)> = self
            .plugin_pages_listed(cx)
            .into_iter()
            .filter_map(|id| {
                let plugin = store.plugin(&id)?;
                let manifest = &plugin.entry.manifest;
                let name = plugin.tr(&manifest.name).to_string();
                let icon = (manifest.icon.as_deref()).map(|file| icons::plugin_asset(&id, file));
                Some((Section::Plugin(id), SharedString::from(name), icon))
            })
            .collect();
        // A plugin's page shows its icon from the manifest (a puzzle piece without one) in the
        // icons' column, so its name lines up with the rest; the other nested pages have none.
        let row =
            |section: Section,
             label: SharedString,
             nested: bool,
             plugin_icon: Option<SharedString>,
             cx: &mut Context<Self>| {
                let selected = section == self.section;
                let icon_color = if selected { ui.accent_text } else { ui.dim };
                let with_icon = !nested || matches!(section, Section::Plugin(_));
                let icon_name = section.icon();
                div()
                    .id(SharedString::from(format!(
                        "settings-section-{}",
                        section.key()
                    )))
                    .flex_none()
                    .h(px(SIDEBAR_ROW_HEIGHT))
                    .px_2()
                    .when(nested && !with_icon, |row| row.pl(px(30.)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .text_color(if selected {
                        ui.foreground
                    } else {
                        ui.text_muted
                    })
                    // The selection's backdrop is the sidebar's own, gliding from row to row.
                    .when(!selected, |row| {
                        row.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(section.clone(), window, cx)
                    }))
                    .when(with_icon, |row| match plugin_icon {
                        Some(path) => row.child(
                            svg()
                                .path(path)
                                .flex_none()
                                .size(px(14.))
                                .text_color(icon_color),
                        ),
                        None => row.child(icon(icon_name, icon_color).flex_none().size(px(14.))),
                    })
                    .child(div().min_w_0().truncate().child(label))
            };
        // Appearance: a heading (it opens its first page) with its pages under it.
        let appearance_open = Section::APPEARANCE.contains(&self.section);
        let mut rows: Vec<AnyElement> = vec![
            div()
                .id("settings-section-appearance")
                .flex_none()
                .h(px(SIDEBAR_ROW_HEIGHT))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .text_color(if appearance_open {
                    ui.foreground
                } else {
                    ui.text_muted
                })
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                .on_click(
                    cx.listener(|this, _, window, cx| this.select(Section::Theme, window, cx)),
                )
                .child(
                    icon(
                        IconName::Palette,
                        if appearance_open {
                            ui.accent_text
                        } else {
                            ui.dim
                        },
                    )
                    .size(px(14.)),
                )
                .child(div().min_w_0().truncate().child(tr("Appearance")))
                .into_any_element(),
        ];
        let selected = self.sidebar_row(cx);
        rows.extend(Section::APPEARANCE.into_iter().map(|section| {
            let label = SharedString::from(section.label());
            row(section, label, true, None, cx).into_any_element()
        }));
        rows.extend(Section::BUILT_IN.into_iter().map(|section| {
            let label = SharedString::from(section.label());
            row(section, label, false, None, cx).into_any_element()
        }));
        rows.extend(
            plugin_pages.into_iter().map(|(section, label, icon)| {
                row(section, label, true, icon, cx).into_any_element()
            }),
        );
        rows.push(row(Section::About, tr("About").into(), false, None, cx).into_any_element());
        rows.push(row(Section::Memory, tr("Memory").into(), false, None, cx).into_any_element());
        // The selection's backdrop, under the rows: it glides to the row chosen (`motion::SMOOTH`).
        let highlight = selected.map(|index| {
            let top = SIDEBAR_PADDING + index as f32 * (SIDEBAR_ROW_HEIGHT + SIDEBAR_ROW_GAP);
            div()
                .absolute()
                .left(px(SIDEBAR_PADDING))
                .right(px(SIDEBAR_PADDING))
                .h(px(SIDEBAR_ROW_HEIGHT))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.list_selected)
                .with_transition(
                    "settings-selection",
                    top,
                    motion::SMOOTH,
                    |highlight, top| highlight.top(px(top)),
                )
        });
        // The rows keep their height: squeezed into a short sidebar, they left the backdrop below
        // its row (0.6.1). They scroll instead, the backdrop with them.
        div()
            .id("settings-sidebar")
            .flex_none()
            .relative()
            .w(px(SIDEBAR_WIDTH))
            .p(px(SIDEBAR_PADDING))
            .flex()
            .flex_col()
            .gap(px(SIDEBAR_ROW_GAP))
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .border_r_1()
            .border_color(ui.divider)
            .children(highlight)
            .children(rows)
    }
}
