use gpui::{App, KeyBinding, actions};

use crate::base::params::{FocusNext, FocusPrevious};
use crate::welcome::ui::guide::{CONTEXT, Slide, Start, open};
use crate::welcome::ui::tour;
use crate::workspace;

// The Help menu's actions: in its namespace, so the palette shows them as "Help: …" with the
// menu's own titles (`search::command_palette::own_title`).
actions!(
    help,
    [
        /// Help → Welcome Guide, the palette: the guide on its first slide (the open one comes
        /// forward).
        OpenGuide,
        /// Help → Keyboard Shortcuts: the guide on the keys to remember.
        ShowShortcuts,
        /// Help → What's New: what this version of Flux brought.
        ShowWhatsNew,
    ]
);

actions!(
    welcome,
    [
        /// The next slide (→, ↵).
        Next,
        /// The previous slide (←).
        Previous,
        /// Closes the guide (Esc) — unless something on the slide has the focus and takes Esc.
        Close,
        /// Closes the guide whatever has the focus (⌘W).
        CloseWindow,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("right", Next, Some(CONTEXT)),
            KeyBinding::new("enter", Next, Some(CONTEXT)),
            KeyBinding::new("left", Previous, Some(CONTEXT)),
            KeyBinding::new("escape", Close, Some(CONTEXT)),
            KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
            KeyBinding::new("shift-tab", FocusPrevious, Some(CONTEXT)),
            KeyBinding::new("cmd-w", CloseWindow, Some(CONTEXT)),
            // On the first launch the guide may be Flux's only window: ⌘Q works in it too.
            KeyBinding::new("cmd-q", workspace::Quit, Some(CONTEXT)),
        ],
    );
    tour::bind_keys(cx);
    // Global: from the menu bar and the palette of any window, and with no window at all. After
    // the action's own update, when the window it came from can be read (its screen).
    cx.on_action(|_: &OpenGuide, cx| {
        cx.defer(|cx| {
            open(Start::Slide(Slide::Welcome), cx);
        })
    });
    cx.on_action(|_: &ShowShortcuts, cx| {
        cx.defer(|cx| {
            if let Some(handle) = open(Start::Slide(Slide::Shortcuts), cx) {
                handle
                    .update(cx, |guide, _, cx| {
                        guide.reference = true;
                        cx.notify();
                    })
                    .ok();
            }
        })
    });
    cx.on_action(|_: &ShowWhatsNew, cx| {
        cx.defer(|cx| {
            open(Start::WhatsNew, cx);
        })
    });
}
