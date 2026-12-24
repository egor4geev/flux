//! Settings → Notifications: Do Not Disturb and every group's display.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::notification_center::{self, Display, NotificationGroup};
use crate::base::notifications::Notification;
use crate::base::params::{
    Choice, Control, Param, ParamList, Section as Part, column, link, note, place, reset_button,
};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView};
use crate::i18n::tr;

/// The columns of the table: a way to show each, the way back to the default.
const MARK_WIDTH: f32 = 92.;

const RESET_WIDTH: f32 = 26.;

/// In a window narrower than this the table is a list of menus.
const TABLE_FROM: f32 = 820.;

/// The parameter of Do Not Disturb; the rest are the groups.
const QUIET: &str = "notifications.do_not_disturb";

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, window, cx| view.render_notifications(window, cx));
    let icon = PageIcon::Named(IconName::Bell);
    Page::new(
        Section::Notifications,
        Group::Basics,
        tr("Notifications"),
        icon,
        body,
    )
    .lead(tr(
        "Results of operations, errors and background tasks go to the Notifications window. A card in the corner shows them at once.",
    ))
    .wide()
    .params(|_, _, cx| params(cx))
}

fn params(cx: &App) -> Vec<Param> {
    let quiet = Param::switch(
        QUIET,
        tr("Do not disturb"),
        settings::do_not_disturb(cx),
        false,
        |on, _, cx| settings::set_do_not_disturb(on, cx),
    )
    .hint(tr(
        "No cards in the corner; notifications still go to the Notifications window.",
    ))
    .words(tr("quiet silence mute"));
    let ways = Display::ALL.map(|display| Choice::new(display.key(), display.label()));
    let groups = notification_center::groups(cx).into_iter().map(|info| {
        let key = info.group.key();
        Param::new(
            format!("notifications.groups.{key}"),
            info.title,
            Control::Select(ways.to_vec()),
            notification_center::display_of(&info.group, cx).key(),
            info.default_display.key(),
            move |value, _, cx| {
                if let Some(display) = value.as_str().and_then(Display::from_key) {
                    settings::set_notification_display(&key, display, cx);
                }
            },
        )
        .heading(tr("How they show"))
        .words(tr("notifications group card journal"))
    });
    std::iter::once(quiet).chain(groups).collect()
}

impl SettingsView {
    fn render_notifications(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut params = params(cx);
        let groups = params.split_off(1);
        let example = link("notification-example", tr("Show an example"), ui)
            .on_click(cx.listener(|this, _, _, cx| this.show_example(cx)));
        let told = note(
            tr(
                "An ordinary card goes away by itself. Errors and unfinished tasks stay until they are closed; a sticky card always does.",
            ),
            ui,
        );
        let quiet = ParamList::new(params);
        if window.viewport_size().width < px(TABLE_FROM) {
            let list = ParamList::new(groups)
                .side(tr("How they show"), example)
                .under(tr("How they show"), told);
            return column().child(quiet).child(list).into_any_element();
        }
        // The cards don't show at all now: the choice waits for them.
        let dim = settings::do_not_disturb(cx);
        let last = groups.len().saturating_sub(1);
        let rows = groups
            .iter()
            .enumerate()
            .map(|(index, param)| table_row(param, index == last, ui));
        let table = div()
            .w_full()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.island)
            .border_1()
            .border_color(ui.island_border)
            .when(dim, |table| table.opacity(0.6))
            .child(table_head(ui))
            .children(rows);
        let table = Part::new(tr("How they show"))
            .side(example)
            .child(table)
            .child(told);
        column().child(quiet).child(table).into_any_element()
    }

    /// A card as the first group shows it now.
    fn show_example(&mut self, cx: &mut Context<Self>) {
        let example = Notification::info(tr("Tests finished"))
            .group(NotificationGroup::General)
            .body(tr("This is how a notification looks."));
        self.workspace
            .update(cx, |workspace, cx| workspace.notify(example, cx))
            .ok();
    }
}

fn table_head(ui: UiColors) -> Div {
    let names = Display::ALL.map(|display| {
        div()
            .flex_none()
            .w(px(MARK_WIDTH))
            .px(px(5.))
            .text_center()
            .line_height(px(14.5))
            .child(display.label())
    });
    div()
        .w_full()
        .min_h(px(44.))
        .px(px(14.))
        .flex()
        .items_center()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(div().flex_1())
        .children(names)
        .child(div().flex_none().w(px(RESET_WIDTH)))
}

/// A group with a radio button in the column of each way.
fn table_row(param: &Param, last: bool, ui: UiColors) -> impl IntoElement + use<> {
    let marks: Vec<_> = param
        .control
        .choices()
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let chosen = param.control.chosen(&param.value) == Some(index);
            let (value, param) = (choice.value.clone(), param.clone());
            let tip = format!("{}: {}", param.label, choice.label);
            div()
                .id(("way", index))
                .flex_none()
                .w(px(MARK_WIDTH))
                .h(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(ui::tooltip(SharedString::from(tip), None))
                .on_click(move |_, window, cx| param.set(&value, window, cx))
                .child(ui::radio("mark", chosen, ui))
        })
        .collect();
    div()
        .id(param.id.clone())
        .relative()
        .w_full()
        .min_h(px(38.))
        .px(px(14.))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(ui.divider)
        .when(last, |row| row.rounded_b(px(ui::RADIUS_MD - 1.)))
        .hover(move |style| style.bg(UiColors::tint(ui.foreground, 0.025)))
        .child(place(param.id.clone()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(div().min_w_0().truncate().child(param.label.clone()))
                .when(param.changed(), |name| {
                    name.child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(ui.accent))
                }),
        )
        .children(marks)
        .child(
            div()
                .flex_none()
                .w(px(RESET_WIDTH))
                .flex()
                .justify_end()
                .children(param.changed().then(|| reset_button(param, ui))),
        )
}
