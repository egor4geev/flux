use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, SharedString, Window, div, img,
    linear_color_stop, linear_gradient, px, relative,
};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::landscape::{Surface, landscape};
use crate::base::params::{Choice, Control, Line, Param, ParamControl, card, link};
use crate::base::settings::FirstPanel;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::settings_look::opening_params;
use crate::frame::settings_view;
use crate::frame::start_screen::display_name;
use crate::i18n::{self, Lang, tr, trf};
use crate::welcome::ui::agents::front_workspace;
use crate::welcome::ui::guide::{BUTTON_HEIGHT, Slide, Start, WelcomeGuide, bar_button, by_tab};
use crate::welcome::ui::pictures::workspace as picture;
use crate::welcome::ui::whats_new::{Choices, Item, Notes, Way};
use crate::workspace::{self, Workspace};

/// Where a version's full release notes are read: the release of its tag.
const RELEASES: &str = "https://github.com/egor4geev/flux/releases/tag/v";

const LOGO: f32 = 46.;

const PICTURE: f32 = 136.;

/// An item's tinted icon tile.
const TILE: f32 = 30.;

/// The room over the logo: the system's window buttons stand there.
const HEAD_TOP: f32 = 46.;

/// The longest name of a project the main button tells.
const NAME_CHARS: usize = 20;

/// Show the release notes first. The optional opening preferences start collapsed.
pub fn render(
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let title = |text| {
        div()
            .text_size(px(15.5))
            .line_height(px(22.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    };
    let choices = guide.news.choices;
    let agents = opening_params(cx).0.enabled;
    let first = match agents {
        true => choices.first,
        false => FirstPanel::Files,
    };
    let page = div()
        .id("whats-new")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&guide.page)
        .px(px(27.))
        .pt(px(4.))
        .pb(px(15.))
        .child(title(tr("What Has Changed")))
        .child(items(guide.news.notes.as_ref(), ui, cx))
        .child(end(guide.news.notes.as_ref(), choices, ui, cx))
        .child(opening_toggle(guide.news.show_opening, ui, cx))
        .when(guide.news.show_opening, |page| {
            page.child(div().mt(px(8.)).mb(px(12.)).child(picture(
                first,
                choices.console,
                choices.compact,
                PICTURE,
                cx,
            )))
            .child(card(rows(first, agents, choices, cx), ui).block())
        });
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(head(guide.news.notes.as_ref(), ui, window, cx))
        .child(page)
        .child(bar(guide, window, cx))
        .into_any_element()
}

/// The landscape at the right, and over it the logo and the name of the version.
fn head(
    notes: Option<&Notes>,
    ui: UiColors,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> Div {
    let page = ui.editor;
    // The page's color goes over the picture: it comes out from the left.
    let veil = linear_gradient(
        90.,
        linear_color_stop(page, 0.05),
        linear_color_stop(Hsla { a: 0., ..page }, 0.8),
    );
    let scene = landscape(Surface::WhatsNew, window, cx).map(|scene| {
        div()
            .absolute()
            .top_0()
            .right_0()
            .h_full()
            .w(relative(0.89))
            .overflow_hidden()
            .child(scene)
            .child(div().absolute().inset_0().bg(veil))
    });
    let name = match notes {
        Some(notes) => trf("What's New in Flux {0}", &[&notes.short_version()]).into(),
        None => SharedString::from(tr("What's New in Flux")),
    };
    let update = notes.map(|notes| {
        div()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(trf("Update · {0}", &[&date_label(&notes.date)]))
    });
    div().relative().flex_none().w_full().children(scene).child(
        div()
            .relative()
            .px(px(24.))
            .pt(px(HEAD_TOP))
            .pb(px(24.))
            .flex()
            .items_center()
            .gap(px(13.))
            .child(img(icons::LOGO).flex_none().size(px(LOGO)))
            .child(
                div().children(update).child(
                    div()
                        .text_size(px(21.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                ),
            ),
    )
}

// --- The choices ---

fn opening_toggle(expanded: bool, ui: UiColors, cx: &mut Context<WelcomeGuide>) -> Div {
    let arrow = if expanded {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    let toggle = link(
        "whats-new-opening",
        tr("What Should a Project Open With?"),
        ui,
    )
    .flex()
    .items_center()
    .gap(px(5.))
    .child(icon(arrow, ui.accent_text).size(px(13.)))
    .on_click(cx.listener(|guide, _: &ClickEvent, _, cx| {
        guide.news.show_opening = !guide.news.show_opening;
        cx.notify();
    }));
    div().mt(px(16.)).flex().child(by_tab(toggle, ui))
}

/// Changes the choices of What's New: they are the page's until the button saves them.
fn choose(
    cx: &Context<WelcomeGuide>,
    change: impl Fn(&mut Choices, bool) + 'static,
) -> impl Fn(bool, &mut Window, &mut App) + 'static {
    let guide = cx.weak_entity();
    move |on, _, cx| {
        guide
            .update(cx, |guide, cx| {
                change(&mut guide.news.choices, on);
                cx.notify();
            })
            .ok();
    }
}

fn rows(
    first: FirstPanel,
    agents: bool,
    choices: Choices,
    cx: &mut Context<WelcomeGuide>,
) -> Vec<Line> {
    let hint = match first {
        _ if !agents => {
            tr("Agents are turned off in Settings → Agents: a project opens with its files.")
        }
        FirstPanel::Agents => tr("A chat opens in the middle. Files stay in tabs."),
        FirstPanel::Files => tr("The project tree on the left, a file in the middle"),
    };
    let set_first = choose(cx, |choices, agents| {
        choices.first = match agents {
            true => FirstPanel::Agents,
            false => FirstPanel::Files,
        }
    });
    let with_icon = |panel: FirstPanel, label, icon| Choice {
        icon: Some(icon),
        ..Choice::new(panel.key(), label)
    };
    let panels = Param::new(
        "whats-new.first",
        tr("Start with"),
        Control::Segments(vec![
            with_icon(FirstPanel::Agents, tr("Agents"), IconName::Agents),
            with_icon(FirstPanel::Files, tr("Files"), IconName::Folder),
        ]),
        first.key(),
        first.key(),
        move |value, window, cx| set_first(*value == FirstPanel::Agents.key(), window, cx),
    )
    .enabled(agents);
    let switch = |id: &'static str, label: &'static str, on: bool, set| {
        ParamControl::new(Param::switch(id, label, on, on, set))
    };
    let mut rows = vec![
        Line::new(tr("Start with"))
            .hint(hint)
            .control(ParamControl::new(panels))
            .level(),
    ];
    if first == FirstPanel::Agents {
        let label = tr("Show the agents’ console on the left");
        let set = choose(cx, |choices, on| choices.console = on);
        rows.push(
            Line::new(label)
                .hint(tr("The list of chats and folders beside the conversation."))
                .control(switch(
                    "whats-new.console",
                    label,
                    choices.console,
                    boxed(set),
                ))
                .level(),
        );
    }
    let label = tr("Compact interface");
    let set = choose(cx, |choices, on| choices.compact = on);
    rows.push(
        Line::new(label)
            .hint(tr("Smaller icons and less space between the rows."))
            .control(switch(
                "whats-new.compact",
                label,
                choices.compact,
                boxed(set),
            ))
            .level(),
    );
    rows
}

type SetSwitch = Box<dyn Fn(bool, &mut Window, &mut App)>;

fn boxed(set: impl Fn(bool, &mut Window, &mut App) + 'static) -> SetSwitch {
    Box::new(set)
}

// --- What has changed ---

fn items(notes: Option<&Notes>, ui: UiColors, cx: &mut Context<WelcomeGuide>) -> AnyElement {
    let lang = i18n::lang();
    let Some(notes) = notes.filter(|notes| !notes.items.is_empty()) else {
        return ui::empty_state(
            IconName::Sparkle,
            tr("No Notes Yet"),
            tr("They haven’t been added to this version."),
            ui,
        )
        .into_any_element();
    };
    let cards: Vec<Div> = notes
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| item_row(index, item, lang, ui, cx))
        .collect();
    div().children(cards).into_any_element()
}

/// An item: its tinted tile, the title and the text, Try It.
fn item_row(
    index: usize,
    item: &Item,
    lang: Lang,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> Div {
    let color = shade(&item.color, ui);
    let tile = div()
        .flex_none()
        .size(px(TILE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(UiColors::tint(color, 0.13))
        .child(icon(item.icon, color).size(px(17.)));
    let words = div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(item.title.get(lang).to_string()),
        )
        .child(
            div()
                .mt(px(3.))
                .text_size(px(13.))
                .line_height(px(19.5))
                .text_color(ui.text_soft)
                .child(item.text.get(lang).to_string()),
        );
    let try_it = item.way.clone().map(|way| {
        let button = ui::quiet_button(("whats-new-try", index), tr("Try It"), ui)
            .text_color(ui.accent_text)
            .on_click(cx.listener(move |guide, _: &ClickEvent, window, cx| {
                try_it(way.clone(), guide, window, cx)
            }));
        by_tab(button, ui)
    });
    div()
        .py(px(13.))
        .flex()
        .items_start()
        .gap(px(13.))
        .when(index > 0, |row| row.border_t_1().border_color(ui.divider))
        .child(tile)
        .child(words)
        .children(try_it)
}

/// Under the cards: the whole notes of the release, and whether this shows after an update.
fn end(
    notes: Option<&Notes>,
    choices: Choices,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> Div {
    let release = notes.map(|notes| {
        let running = crate::welcome::ui::whats_new::RUNNING;
        let version = if running.split('-').next() == Some(notes.version.as_str()) {
            running
        } else {
            &notes.version
        };
        let page = format!("{RELEASES}{version}");
        link("whats-new-release-notes", tr("Release Notes"), ui)
            .flex()
            .items_center()
            .gap(px(5.))
            .child(icon(IconName::ArrowUpRight, ui.accent_text).size(px(13.)))
            .on_click(move |_, _, cx| crate::base::links::open_url(&page, cx))
    });
    let label = tr("Show after updates");
    let on = choices.after_updates;
    let set = choose(cx, |choices, on| choices.after_updates = on);
    div()
        .mt(px(4.))
        .pt(px(14.))
        .min_h(px(44.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_t_1()
        .border_color(ui.divider)
        .text_size(px(12.5))
        .text_color(ui.text_muted)
        .children(release)
        .child(div().flex_1())
        .child(label)
        .child(ParamControl::new(Param::switch(
            "whats-new.after",
            label,
            on,
            on,
            set,
        )))
}

// --- The ways out ---

/// Later leaves everything as it was; the main button saves the choices and goes to the project.
fn bar(guide: &WelcomeGuide, window: &Window, cx: &mut Context<WelcomeGuide>) -> Div {
    let ui = Theme::ui(cx);
    let changed = guide.news.choices != Choices::current(cx);
    let later = match changed {
        true => tr("Don’t Save"),
        false => tr("Later"),
    };
    let later = bar_button("whats-new-later", None, later, ui)
        .on_click(cx.listener(|guide, _: &ClickEvent, window, cx| guide.close(window, cx)));
    let label = match project_in_front(cx) {
        Some(name) => trf("Save and Open {0}", &[&name]),
        None => tr("Save").to_string(),
    };
    let save_button = ui::primary_button("whats-new-save", label, true, ui)
        .h(px(BUTTON_HEIGHT))
        .on_click(cx.listener(|guide, _: &ClickEvent, window, cx| save(guide, window, cx)));
    let ring = guide.leads(window);
    div()
        .flex_none()
        .px(px(20.))
        .py(px(13.))
        .flex()
        .items_center()
        .justify_between()
        .border_t_1()
        .border_color(ui.divider)
        .child(later)
        .child(ui::focus_halo(
            save_button,
            "whats-new-save-focus",
            ring,
            ui,
        ))
}

/// The project of the Flux window in front, by its name.
fn project_in_front(cx: &App) -> Option<String> {
    let window = front_workspace(cx)?;
    let name = display_name(window.read(cx).ok()?.root()?).to_string();
    if name.chars().count() <= NAME_CHARS {
        return Some(name);
    }
    let short: String = name.chars().take(NAME_CHARS).collect();
    Some(format!("{short}…"))
}

/// Save: the choices go to the settings, and the window in front shows them.
pub fn save(guide: &mut WelcomeGuide, window: &mut Window, cx: &mut Context<WelcomeGuide>) {
    let (before, chosen) = (Choices::current(cx), guide.news.choices);
    chosen.save(before, cx);
    let front = front_workspace(cx);
    guide.close(window, cx);
    let relaid = (before.first, before.console) != (chosen.first, chosen.console);
    // After this update: the guide's window is being updated, another one can't be meanwhile.
    cx.defer(move |cx| {
        let Some(front) = front else {
            return;
        };
        front
            .update(cx, |workspace, window, cx| {
                window.activate_window();
                if workspace.root().is_none() {
                    return;
                }
                workspace.leave_home(window, cx);
                if relaid {
                    workspace.lay_out_as_chosen(window, cx);
                }
            })
            .ok();
    });
}

/// Try It: the way of the item opens in the Flux window in front (a new start window when there is
/// none), and What's New goes. The guide's own action shows the guide right here.
fn try_it(way: Way, guide: &mut WelcomeGuide, window: &mut Window, cx: &mut Context<WelcomeGuide>) {
    if way == Way::Action("welcome::OpenGuide".to_string()) {
        return guide.go(Start::Slide(Slide::Welcome), window, cx);
    }
    let front = front_workspace(cx);
    guide.close(window, cx);
    cx.defer(move |cx| {
        let front = front.or_else(|| workspace::open_startup_windows(None, Vec::new(), cx));
        let Some(front) = front else {
            return;
        };
        front
            .update(cx, |workspace, window, cx| {
                window.activate_window();
                go(way, workspace, window, cx);
            })
            .ok();
    });
}

fn go(way: Way, workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    match way {
        Way::Settings(section, Some(place)) => {
            settings_view::open_at(workspace, section, place.into(), window, cx)
        }
        Way::Settings(section, None) => settings_view::open(workspace, section, window, cx),
        Way::Action(name) => match cx.build_action(&name, None) {
            Ok(action) => window.dispatch_action(action, cx),
            Err(_) => log::warn!("what's new: no action `{name}`"),
        },
    }
}

/// A shade of the theme by its token's name; the accent for a name it doesn't know.
fn shade(name: &str, ui: UiColors) -> Hsla {
    match name {
        "blue" => ui.blue,
        "indigo" => ui.indigo,
        "violet" => ui.violet,
        "pink" => ui.pink,
        "red" => ui.red,
        "orange" => ui.orange,
        "amber" => ui.amber,
        "lime" => ui.lime,
        "green" => ui.green,
        "teal" => ui.teal,
        "cyan" => ui.cyan,
        "claude" => ui.claude,
        "foreground" => ui.foreground,
        _ => ui.accent,
    }
}

/// "2026-10-15" → «15 October 2026» in the interface language; a date it can't read — as it is.
pub(in crate::welcome::ui::whats_new) fn date_label(date: &str) -> String {
    let mut parts = date.split('-').map(|part| part.parse::<u32>().ok());
    let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return date.to_string();
    };
    let template = match month {
        1 => "{0} January {1}",
        2 => "{0} February {1}",
        3 => "{0} March {1}",
        4 => "{0} April {1}",
        5 => "{0} May {1}",
        6 => "{0} June {1}",
        7 => "{0} July {1}",
        8 => "{0} August {1}",
        9 => "{0} September {1}",
        10 => "{0} October {1}",
        11 => "{0} November {1}",
        12 => "{0} December {1}",
        _ => return date.to_string(),
    };
    trf(template, &[&day, &year])
}
