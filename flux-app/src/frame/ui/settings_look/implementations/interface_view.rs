use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Div, Entity, Focusable as _, IntoElement,
    MouseButton, Pixels, Render, Window, anchored, canvas, deferred, div, point, px,
};

use crate::base::components as ui;
use crate::base::contributions::Contributions;
use crate::base::icon_themes::{self, IconThemeInfo};
use crate::base::icons::{FileIcon, IconName, icon};
use crate::base::params::{
    Line, Param, ParamList, Section, by_keys, card, column, link, note, place, reset_button,
};
use crate::base::picker::Picker;
use crate::base::theme::Theme;
use crate::frame::appearance_settings::sample_icons;
use crate::frame::ui::settings_look::implementations::interface_params::ICONS;
use crate::frame::ui::settings_look::{
    FontButton, FontKind, FontList, InterfaceView, OpenFonts, interface_params, miniature,
};
use crate::i18n::tr;
use crate::plugins::PluginStore;

/// The plugin with Flux's own icons.
const OWN_ICONS: &str = "flux.icons";

/// Between the button and its list.
const LIST_GAP: Pixels = px(4.);

impl InterfaceView {
    pub(in crate::frame::ui) fn new(
        more_icons: impl Fn(&mut Window, &mut App) + 'static,
        plugins: Entity<PluginStore>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = vec![
            // Sets of icons come and go with their plugins; the tools of the strips too.
            cx.observe_global::<Contributions>(|_, cx| cx.notify()),
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
        ];
        let button = |cx: &mut Context<Self>| FontButton {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            place: Rc::new(Cell::default()),
            closing: false,
        };
        Self {
            plugins,
            more_icons: Rc::new(more_icons),
            interface_font: button(cx),
            code_font: button(cx),
            fonts: None,
            _subscriptions: subscriptions,
        }
    }

    /// The page went out of sight: its list goes too.
    pub(in crate::frame::ui) fn left(&mut self, cx: &mut Context<Self>) {
        if self.fonts.take().is_some() {
            cx.notify();
        }
    }

    fn button(&mut self, kind: FontKind) -> &mut FontButton {
        match kind {
            FontKind::Interface => &mut self.interface_font,
            FontKind::Code => &mut self.code_font,
        }
    }

    fn open_fonts(&mut self, kind: FontKind, window: &mut Window, cx: &mut Context<Self>) {
        let list = FontList::new(kind, cx);
        let row = list.row_of(kind.chosen(cx).as_deref());
        let list = cx.new(|cx| {
            let mut picker = Picker::new(list, window, cx);
            picker.set_selected(row, cx);
            picker
        });
        window.focus(&list.focus_handle(cx));
        let closed = cx.subscribe_in(
            &list,
            window,
            move |this, _, _: &DismissEvent, window, cx| {
                this.fonts = None;
                window.focus(&this.button(kind).focus.clone());
                cx.notify();
            },
        );
        self.fonts = Some(OpenFonts {
            kind,
            list,
            _closed: closed,
        });
        cx.notify();
    }

    /// The font in use, written with it, and the list under it.
    fn render_font(
        &mut self,
        kind: FontKind,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let open = self.fonts.as_ref().is_some_and(|fonts| fonts.kind == kind);
        let button = self.button(kind);
        let (focus, measured) = (button.focus.clone(), button.place.clone());
        let place = measured.get();
        let ring = open || (by_keys() && focus.is_focused(window));
        // A font that isn't installed isn't in use: its name stays, in the one that is.
        let name = kind.chosen(cx).unwrap_or(kind.own_name().to_string());
        let list = self
            .fonts
            .as_ref()
            .filter(|fonts| fonts.kind == kind)
            .map(|fonts| {
                let list = div()
                    .occlude()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.fonts = None;
                        cx.notify();
                    }))
                    .child(fonts.list.clone());
                deferred(
                    anchored()
                        .anchor(gpui::Corner::TopRight)
                        .position(point(place.right(), place.bottom() + LIST_GAP))
                        .snap_to_window_with_margin(px(8.))
                        .child(list),
                )
                .with_priority(1)
            });
        let button = div()
            .id(kind.id())
            .track_focus(&focus)
            .relative()
            .h(px(28.))
            .min_w(px(128.))
            .max_w(px(250.))
            .pl(px(10.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ui::RADIUS_SM))
            .bg(ui.input_background)
            .border_1()
            .cursor_pointer()
            .hover(move |button| button.bg(ui.hover))
            .active(move |button| button.bg(ui.pressed))
            .child(
                canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(kind.used())
                    .child(name),
            )
            .child(icon(IconName::ChevronDown, ui.text_muted).size(px(12.)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| this.button(kind).closing = open),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if !std::mem::take(&mut this.button(kind).closing) {
                    this.open_fonts(kind, window, cx);
                }
            }));
        div()
            .child(ui::focus_field(button, "font-focus", ring, ui))
            .children(list)
            .into_any_element()
    }

    /// The sets of icons, a row each with a few of its icons.
    fn render_icons(&self, param: &Param, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let sets = icon_themes::available();
        let active = icon_themes::active();
        let last = sets.len().saturating_sub(1);
        let rows: Vec<AnyElement> = sets
            .iter()
            .enumerate()
            .map(|(index, set)| {
                let chosen = active.as_ref() == Some(&set.name);
                self.icon_set(index, set, chosen, param.clone(), cx)
                    .when(index == 0, |row| row.rounded_t(px(ui::RADIUS_MD - 1.)))
                    .when(index == last, |row| row.rounded_b(px(ui::RADIUS_MD - 1.)))
                    .into_any_element()
            })
            .collect();
        let more_icons = self.more_icons.clone();
        let more = link("more-icons", tr("Other sets"), ui)
            .on_click(move |_, window, cx| more_icons(window, cx));
        let reset = param
            .changed()
            .then(|| div().my(px(-4.)).child(reset_button(param, ui)));
        let section = Section::new(tr("File Icons"));
        let section = match reset {
            Some(reset) => section.side(reset),
            None => section,
        };
        section.side(more).child(
            div().relative().child(place(ICONS)).child(if rows.is_empty() {
                note(
                    tr(
                        "No sets of icons: the plugins that bring them are turned off. Files show plain icons.",
                    ),
                    ui,
                )
            } else {
                card(rows, ui)
            }),
        )
    }

    fn icon_set(
        &self,
        index: usize,
        set: &IconThemeInfo,
        chosen: bool,
        param: Param,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let ui = Theme::ui(cx);
        let source = match self.plugins.read(cx).plugin(&set.plugin) {
            _ if set.plugin.as_ref() == OWN_ICONS => tr("Come with Flux").to_string(),
            Some(plugin) => plugin.name().to_string(),
            None => set.plugin.to_string(),
        };
        let samples = sample_icons(&set.name, &ui);
        let name = set.name.to_string();
        let line = Line::new(set.name.clone())
            .icon(ui::radio(("icon-set-radio", index), chosen, ui))
            .control(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(samples.iter().map(FileIcon::render)),
            );
        // A set named as its plugin says it once.
        let line = match source == name {
            true => line,
            false => line.hint(source),
        };
        div()
            .id(("icon-set", index))
            .cursor_pointer()
            .hover(move |row| row.bg(ui.hover))
            .active(move |row| row.bg(ui.pressed))
            .focusable()
            .tab_index(0)
            .when(by_keys(), |row| {
                row.focus(move |row| row.bg(ui.accent_soft))
            })
            .on_click(move |_, window, cx| param.set(&name.clone().into(), window, cx))
            .child(line)
    }
}

impl Render for InterfaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (icons, params): (Vec<Param>, Vec<Param>) = interface_params(cx)
            .into_iter()
            .partition(|param| param.id == ICONS);
        let [interface, code] =
            [FontKind::Interface, FontKind::Code].map(|kind| self.render_font(kind, window, cx));
        let icons = icons.first().map(|param| self.render_icons(param, cx));
        column()
            .child(miniature(self.plugins.read(cx), window, cx))
            .child(
                ParamList::new(params)
                    .own(FontKind::Interface.id(), interface)
                    .own(FontKind::Code.id(), code),
            )
            .children(icons)
    }
}
