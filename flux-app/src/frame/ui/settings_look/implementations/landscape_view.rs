use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, Stateful, Window, div,
    px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::landscape::{DayPeriod, LandscapeCards, Surface, landscape};
use crate::base::params::{Param, ParamList, Section, column, note, place, reset_button};
use crate::base::settings::{self, LandscapeScene, LandscapeTime};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::settings_look::implementations::choice_cards::tick;
use crate::frame::ui::settings_look::implementations::landscape_params::{
    SCENE, SCENES, TIME, TIMES, scene_name, time_name,
};
use crate::frame::ui::settings_look::{CARD_RADIUS, LandscapeView, choice_card, landscape_params};
use crate::i18n::tr;

const SCENE_HEIGHT: f32 = 212.;

const SCENE_PICTURE: f32 = 88.;

const TIME_PICTURE: f32 = 58.;

/// Narrower, the cards stand closer: two scenes and three times in a row.
const NARROW: f32 = 900.;

impl LandscapeView {
    pub(in crate::frame::ui) fn new(cx: &mut Context<Self>) -> Self {
        let pictures = cx.new(LandscapeCards::new);
        let subscriptions = vec![
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe(&pictures, |_, _, cx| cx.notify()),
        ];
        Self {
            pictures,
            _subscriptions: subscriptions,
        }
    }

    /// The scene as the screens have it now, with what it is written on it.
    fn render_scene(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let kept = settings::landscape(cx);
        let picture = landscape(Surface::Sample, window, cx);
        let empty = picture.is_none().then(|| no_picture(20., ui));
        let mut told = vec![scene_name(kept.scene)];
        if kept.scene != LandscapeScene::Off {
            let period = TIMES
                .into_iter()
                .map(|(time, _)| time)
                .find(|time| *time != LandscapeTime::Auto && same_light(*time, kept.time))
                .unwrap_or(kept.time);
            told.push(time_name(period));
            if kept.time == LandscapeTime::Auto {
                told.push(time_name(LandscapeTime::Auto));
            }
        }
        let name = told.remove(0);
        let rest = told.join(" · ");
        div()
            .relative()
            .w_full()
            .h(px(SCENE_HEIGHT))
            .rounded(px(ui::RADIUS_LG))
            .bg(ui.editor)
            .border_1()
            .border_color(ui.island_border)
            .children(picture)
            .children(empty)
            .child(
                div()
                    .absolute()
                    .left(px(14.))
                    .bottom(px(14.))
                    .h(px(26.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(ui::RADIUS_SM))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .text_size(px(theme::TEXT_SM))
                    .child(div().font_weight(FontWeight::MEDIUM).child(name))
                    .children(
                        (!rest.is_empty()).then(|| div().text_color(ui.text_muted).child(rest)),
                    ),
            )
    }

    fn render_times(&self, param: &Param, columns: u16, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let theme = Theme::get(cx);
        let kept = settings::landscape(cx);
        let cards = TIMES.into_iter().enumerate().map(|(index, (time, hours))| {
            let picture =
                LandscapeCards::picture(&self.pictures, kept.scene, time, theme, CARD_RADIUS);
            let chosen = time == kept.time;
            let clock = (time == LandscapeTime::Auto).then(|| {
                div()
                    .absolute()
                    .top(px(5.))
                    .right(px(5.))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(ui.elevated)
                    .child(icon(IconName::Clock, ui.text_soft).size(px(12.)))
            });
            let hours = if hours.is_empty() {
                tr("By the clock")
            } else {
                hours
            };
            let param = param.clone();
            choice_card(
                ("time", index),
                div().size_full().child(picture).children(clock),
                TIME_PICTURE,
                time_name(time),
                chosen.then(|| tick(ui)),
                chosen,
                ui,
            )
            .child(
                div()
                    .mt(px(-4.))
                    .px(px(6.))
                    .pb(px(5.))
                    .truncate()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(hours),
            )
            .on_click(move |_, window, cx| param.set(&time.key().into(), window, cx))
        });
        grid(columns).children(cards)
    }
}

/// The scenes to choose from, on the page of Settings.
fn scene_cards(pictures: &Entity<LandscapeCards>, param: &Param, columns: u16, cx: &App) -> Div {
    let cards = cards_of_scenes(pictures, param, SCENE_PICTURE, true, cx);
    grid(columns).children(cards)
}

/// The scene to choose, without the rest of the page.
pub(crate) fn landscape_param(cx: &App) -> Option<Param> {
    landscape_params(cx)
        .into_iter()
        .find(|param| param.id == SCENE)
}

/// The same in one row of small cards; the frame alone tells the chosen one.
pub(crate) fn small_scene_cards(
    pictures: &Entity<LandscapeCards>,
    height: f32,
    cx: &App,
) -> Option<Div> {
    let param = landscape_param(cx)?;
    let cards = cards_of_scenes(pictures, &param, height, false, cx);
    let row = grid(SCENES.len() as u16).gap(px(8.));
    Some(row.children(cards.map(|card| card.text_center())))
}

fn cards_of_scenes(
    pictures: &Entity<LandscapeCards>,
    param: &Param,
    height: f32,
    ticks: bool,
    cx: &App,
) -> impl Iterator<Item = Stateful<Div>> {
    let ui = Theme::ui(cx);
    let theme = Theme::get(cx);
    let kept = settings::landscape(cx);
    SCENES.into_iter().enumerate().map(move |(index, scene)| {
        let picture = match scene {
            LandscapeScene::Off => no_picture(16., ui)
                .bg(ui.editor)
                .rounded(px(CARD_RADIUS))
                .into_any_element(),
            _ => LandscapeCards::picture(pictures, scene, kept.time, theme, CARD_RADIUS)
                .into_any_element(),
        };
        let chosen = scene == kept.scene;
        let param = param.clone();
        choice_card(
            ("scene", index),
            picture,
            height,
            scene_name(scene),
            (chosen && ticks).then(|| tick(ui)),
            chosen,
            ui,
        )
        .on_click(move |_, window, cx| param.set(&scene.key().into(), window, cx))
    })
}

/// The light of the two is the same now.
fn same_light(one: LandscapeTime, other: LandscapeTime) -> bool {
    DayPeriod::now(one) == DayPeriod::now(other)
}

fn grid(columns: u16) -> Div {
    div().grid().grid_cols(columns).gap(px(10.))
}

/// Where a picture would be.
fn no_picture(size: f32, ui: UiColors) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(IconName::Hidden, ui.text_muted).size(px(size)))
}

/// A section of cards that choose the value of `param`.
fn cards(param: &Param, cards: Div, under: Option<AnyElement>, ui: UiColors) -> Section {
    let section = Section::new(param.heading.clone());
    let section = match param.changed() {
        true => section.side(div().my(px(-4.)).child(reset_button(param, ui))),
        false => section,
    };
    section
        .child(div().relative().child(place(param.id.clone())).child(cards))
        .children(under)
}

impl Render for LandscapeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let narrow = window.viewport_size().width < px(NARROW);
        let (scenes, times) = if narrow { (2, 3) } else { (3, 5) };
        let mut rest = Vec::new();
        let mut page = column().child(self.render_scene(window, cx));
        for param in landscape_params(cx) {
            if param.id == SCENE {
                let found = scene_cards(&self.pictures, &param, scenes, cx);
                page = page.child(cards(&param, found, None, ui));
            } else if param.id == TIME {
                let found = self.render_times(&param, times, cx);
                let truth = note(
                    tr(
                        "The time of day changes only the light of the picture. Light or dark colors are chosen in Appearance.",
                    ),
                    ui,
                );
                page = page.child(cards(&param, found, Some(truth.into_any_element()), ui));
            } else {
                rest.push(param);
            }
        }
        page.when(!rest.is_empty(), |page| page.child(ParamList::new(rest)))
    }
}
