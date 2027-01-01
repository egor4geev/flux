//! Buttons: icon, toggle, text, copy, primary and busy ones, the switch.

use gpui::prelude::*;
use gpui::{
    AnyElement, Div, ElementId, FontWeight, Hsla, IntoElement, SharedString, Stateful, div, px,
};

use crate::icons::{self, IconName, icon};
use crate::motion::{self, TransitionExt};
use crate::theme::UiColors;
use crate::ui::components::{Copied, ICON_BUTTON_SIZE, RADIUS_SM};

/// Button hover group: the icon changes color when the mouse is over the button.
const BUTTON_GROUP: &str = "icon-button";

/// The text of a button.
const BUTTON_TEXT: f32 = 13.;

/// A square icon button ([`ICON_BUTTON_SIZE`]): a muted icon, a backdrop on hover. The action is the caller's `on_click`, the
/// tooltip is `tooltip(ui::tooltip(..))`.
pub fn icon_button(id: impl Into<ElementId>, name: IconName, ui: UiColors) -> Stateful<Div> {
    button_base(id, ui)
        .hover(move |style| style.bg(ui.hover))
        .child(button_icon(icon(name, ui.text_muted), ui))
}

/// Toggle (case, whole word, regex): when on, an accent backdrop and icon. Turning on or off, the
/// backdrop and the icon's color crossfade ([`motion::FADE`]).
pub fn toggle_button(
    id: impl Into<ElementId>,
    name: IconName,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    toggle_base(id, on, ui).child(toggle_icon(icon(name, ui.text_muted), on, ui))
}

/// [`icon_button`] with an icon by its asset path: a plugin's SVG (stage 8).
pub fn icon_button_at(
    id: impl Into<ElementId>,
    path: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    button_base(id, ui)
        .hover(move |style| style.bg(ui.hover))
        .child(button_icon(icons::icon_at(path, ui.text_muted), ui))
}

/// [`icon_button`] with a resolved `PluginIcon` (preserves full-color brand icons).
pub fn icon_button_plugin(
    id: impl Into<ElementId>,
    glyph: &crate::icons::PluginIcon,
    ui: UiColors,
) -> Stateful<Div> {
    if matches!(glyph, crate::icons::PluginIcon::Brand(_)) {
        return button_base(id, ui)
            .hover(move |style| style.bg(ui.hover))
            .child(glyph.render(ui.text_muted));
    }
    icon_button_at(id, glyph.path(), ui)
}

/// [`toggle_button`] with an icon by its asset path: a plugin's tool window in the launchpad.
pub fn toggle_button_at(
    id: impl Into<ElementId>,
    path: impl Into<SharedString>,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    toggle_base(id, on, ui).child(toggle_icon(
        crate::icons::icon_at(path, ui.text_muted),
        on,
        ui,
    ))
}

/// The icon of an icon button: muted, the foreground color while the mouse is over the button. Its
/// id lets the color fade with the button's backdrop.
fn button_icon(icon: gpui::Svg, ui: UiColors) -> Stateful<gpui::Svg> {
    icon.size(px(15.))
        .id("icon")
        .group_hover(BUTTON_GROUP, move |style| style.text_color(ui.foreground))
}

/// A toggle's button with its accent backdrop, faded in as much as the toggle is on.
fn toggle_base(id: impl Into<ElementId>, on: bool, ui: UiColors) -> Stateful<Div> {
    // A gpui element's `hover` can be set only once (a second call panics), so the button base has
    // none: the regular and the enabled variants each set their own. Over the backdrop of an
    // enabled toggle, the hover adds as much accent again as the backdrop has.
    let hover = if on {
        UiColors::tint(ui.accent, 0.12)
    } else {
        ui.hover
    };
    button_base(id, ui)
        .relative()
        .hover(move |style| style.bg(hover))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIUS_SM))
                .with_transition(
                    "backdrop",
                    if on { 1. } else { 0. },
                    motion::FADE,
                    move |backdrop, t| backdrop.bg(ui.accent_soft.opacity(t)),
                ),
        )
}

/// A toggle's icon: accent when on, muted (the foreground under the mouse) when off.
fn toggle_icon(icon: gpui::Svg, on: bool, ui: UiColors) -> impl IntoElement {
    icon.size(px(15.))
        .id("icon")
        .when(!on, move |icon| {
            icon.group_hover(BUTTON_GROUP, move |style| style.text_color(ui.foreground))
        })
        .with_transition(
            "icon-color",
            if on { ui.accent_text } else { ui.text_muted },
            motion::FADE,
            |icon, color| icon.text_color(color),
        )
}

/// A button with a text label (Update, Delete in Settings): quiet, with a border, on a field's
/// background; `danger` — the label in the error color.
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    danger: bool,
    ui: UiColors,
) -> Stateful<Div> {
    text_button_frame(id, danger, ui).child(label.into())
}

/// A [`text_button`] with an icon before its label.
pub fn text_icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    text_button_frame(id, false, ui)
        .gap(px(6.))
        .child(icon(name, ui.text_muted).size(px(14.)))
        .child(label.into())
}

/// The second choice beside a [`primary_button`] in a message (Show Log): a label with no frame,
/// a backdrop under the mouse.
pub fn quiet_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    label_frame(id)
        .text_color(ui.text_soft)
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(move |style| motion::press(style.bg(ui.pressed)))
        .child(label.into())
}

/// A [`text_button`] without its label.
fn text_button_frame(id: impl Into<ElementId>, danger: bool, ui: UiColors) -> Stateful<Div> {
    label_frame(id)
        .border_1()
        .border_color(ui.input_border)
        .bg(ui.input_background)
        .text_color(if danger { ui.error } else { ui.foreground })
        .hover(move |style| style.bg(over(ui.input_background, ui.hover)))
        .active(move |style| motion::press(style.bg(over(ui.input_background, ui.pressed))))
}

/// The size and the text of a button with a label.
fn label_frame(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(ICON_BUTTON_SIZE))
        .px(px(11.))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .rounded(px(RADIUS_SM))
        .text_size(px(BUTTON_TEXT))
        .cursor_pointer()
}

/// `veil` (a hover, a press) laid over `background`, which may be translucent itself.
fn over(background: Hsla, veil: Hsla) -> Hsla {
    let blended = background.blend(veil);
    Hsla {
        a: background.a + veil.a * (1. - background.a),
        ..blended
    }
}

/// How much an unavailable button is dimmed ([`available`]).
pub const UNAVAILABLE_OPACITY: f32 = 0.45;

/// How much of its color an unavailable main button keeps.
const UNAVAILABLE_FILL: f32 = 0.16;

/// A button — [`text_button`], [`icon_button`], [`primary_button`] — available or not: unavailable,
/// it is dimmed, takes no hover or press (no backdrop, no spring) and shows the arrow; the caller
/// adds `on_click` only when it is available. Dimming and coming back fade ([`motion::FADE`]), as a
/// button becomes unavailable while a task runs. The button stays buildable (`on_click`, `tooltip`,
/// styles); its id keys the fade.
pub fn available(button: Stateful<Div>, enabled: bool) -> motion::Transition<Stateful<Div>, f32> {
    let mut button = button;
    let id = ElementId::NamedChild(
        Box::new(
            button
                .interactivity()
                .element_id
                .clone()
                .unwrap_or_else(|| "button".into()),
        ),
        "available".into(),
    );
    if !enabled {
        button.interactivity().clear_interaction_styles();
        button = button.cursor_default();
    }
    let target = if enabled { 1. } else { UNAVAILABLE_OPACITY };
    button.with_transition(id, target, motion::FADE, |button, opacity| {
        button.opacity(opacity)
    })
}

/// A [`text_button`] that copies: "Copy", and for a moment after a press ([`Copied::now`]) a check
/// and "Copied" in the success color; the label crossfades ([`motion::FADE`]) both ways.
pub fn copy_button(id: impl Into<ElementId>, copied: &Copied, ui: UiColors) -> Stateful<Div> {
    copying(id, copied, div().child(crate::i18n::tr("Copy")), ui)
}

/// A [`copy_button`] that names what it copies, with the icon of copying before it.
pub fn copy_text_button(
    id: impl Into<ElementId>,
    copied: &Copied,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    let label = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(icon(IconName::Copy, ui.text_muted).size(px(14.)))
        .child(label.into());
    copying(id, copied, label, ui)
}

fn copying(id: impl Into<ElementId>, copied: &Copied, label: Div, ui: UiColors) -> Stateful<Div> {
    let copied = copied.showing();
    let label = if copied {
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_color(ui.success)
            .child(icon(IconName::Check, ui.success).size(px(12.)))
            .child(crate::i18n::tr("Copied"))
    } else {
        label
    };
    // Keyed by what it says: the new label fades in where the old one was.
    text_button_frame(id, false, ui)
        .child(motion::Appear::fade().apply(if copied { "copied" } else { "copy" }, label))
}

/// An on/off switch: a pill with a muted knob, accent when on. Flipped, the knob glides across with a
/// bounce ([`motion::BOUNCE`]), stretching on the way as a drop would and pressing into the end, and
/// the track's color follows it.
pub fn switch(id: impl Into<ElementId>, on: bool, ui: UiColors) -> Stateful<Div> {
    const WIDTH: f32 = 34.;
    const HEIGHT: f32 = 20.;
    const KNOB: f32 = 14.;
    /// How much wider the knob is halfway across.
    const STRETCH: f32 = 5.;
    let inset = (HEIGHT - KNOB) / 2.;
    let travel = WIDTH - KNOB - 2. * inset;
    div()
        .id(id)
        .flex_none()
        .relative()
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .cursor_pointer()
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(HEIGHT / 2.))
                .with_transition(
                    "switch",
                    if on { 1. } else { 0. },
                    motion::BOUNCE,
                    move |track, t| {
                        let along = t.clamp(0., 1.);
                        // Past either end (the spring's overshoot) the knob presses into the end and
                        // squishes instead of leaving the track.
                        let squish = travel * (t - along).abs();
                        let width = KNOB + STRETCH * (std::f32::consts::PI * along).sin() - squish;
                        let left = if t > 1. {
                            WIDTH - inset - width
                        } else if t < 0. {
                            inset
                        } else {
                            inset + KNOB / 2. + travel * along - width / 2.
                        };
                        track.bg(motion::mix(ui.pressed, ui.accent, along)).child(
                            div()
                                .absolute()
                                .top(px(inset))
                                .left(px(left))
                                .w(px(width))
                                .h(px(KNOB))
                                .rounded(px(KNOB / 2.))
                                .bg(motion::mix(ui.text_muted, ui.on_accent, along)),
                        )
                    },
                ),
        )
}

fn button_base(id: impl Into<ElementId>, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .group(BUTTON_GROUP)
        .flex_none()
        .size(px(ICON_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .active(move |style| motion::press(style.bg(ui.pressed)))
}

/// The main button of a window (Commit, Push): solid accent; dimmed when unavailable.
pub fn primary_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    ui: UiColors,
) -> Stateful<Div> {
    filled_button(id, label, ui.accent, enabled, ui)
}

/// The main button of a question about something that doesn't come back (Delete, Roll Back): solid red.
pub fn danger_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    ui: UiColors,
) -> Stateful<Div> {
    filled_button(id, label, ui.error, enabled, ui)
}

fn filled_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    fill: Hsla,
    enabled: bool,
    ui: UiColors,
) -> Stateful<Div> {
    // Unavailable, it is paler, but its label can still be read: it may say what is waited for
    // («Get a code in 1:59»).
    let (shown, label_color) = match enabled {
        true => (fill, ui.label_on(fill)),
        false => (UiColors::tint(fill, UNAVAILABLE_FILL), ui.text_muted),
    };
    div()
        .id(id)
        .flex_none()
        .h(px(ICON_BUTTON_SIZE))
        .px(px(12.))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .rounded(px(RADIUS_SM))
        .bg(shown)
        .text_size(px(BUTTON_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(label_color)
        .when(enabled, move |button| {
            button
                .cursor_pointer()
                .hover(move |style| style.bg(motion::mix(fill, gpui::black(), 0.07)))
                .active(move |style| {
                    motion::press(style.bg(motion::mix(fill, gpui::black(), 0.14)))
                })
        })
        .child(label.into())
}

/// The design system's spinner: a dot pulsing while work goes on (a setting's "Checking…", a busy
/// button); a still one with the animations off. `id` keys its animation.
pub fn pulse_dot(id: impl Into<ElementId>, size: f32, color: Hsla) -> AnyElement {
    use gpui::{Animation, AnimationExt as _};
    let dot = div()
        .flex_none()
        .size(px(size))
        .rounded(px(size / 2.))
        .bg(color);
    if !motion::enabled() {
        return dot.opacity(0.65).into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

/// A button at work after its press (a sign-in's Next while the server answers): the spinner in
/// place of its icon, its label, and no hover or press — the caller adds no `on_click`. `primary`
/// — the accent button; without a label, an icon button's square.
pub fn busy_button(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    primary: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let id = id.into();
    let spinner = pulse_dot(
        ElementId::NamedChild(Box::new(id.clone()), "busy".into()),
        7.,
        if primary {
            ui.accent_label()
        } else {
            ui.accent
        },
    );
    let frame = div()
        .id(id)
        .flex_none()
        .h(px(ICON_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(px(RADIUS_SM))
        .whitespace_nowrap()
        .text_size(px(BUTTON_TEXT));
    let frame = match &label {
        None => frame.w(px(ICON_BUTTON_SIZE)),
        Some(_) if primary => frame
            .pl(px(10.))
            .pr(px(12.))
            .bg(ui.accent)
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.accent_label()),
        Some(_) => frame
            .pl(px(9.))
            .pr(px(10.))
            .border_1()
            .border_color(ui.input_border)
            .bg(ui.input_background)
            .text_color(ui.foreground),
    };
    frame.child(spinner).children(label)
}
