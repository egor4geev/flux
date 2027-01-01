//! UI verification scenarios (the `scenario` feature, not part of the regular build).
//!
//! The agent can't press keys in the window: it has no Accessibility permission. So keystrokes are
//! fed from inside the app along the same path as real ones: `Window::dispatch_keystroke` goes
//! through the keymap and key contexts, and printable characters go through the input handler.
//!
//! - `FLUX_SCENARIO` — steps separated by spaces:
//!   - `cmd-s`, `enter`, `space`, `left` — a keystroke in gpui keymap syntax;
//!   - `native-k` — type k through the AppKit responder of the scenario window;
//!   - `type:text` — type the text character by character (a space is a separate `space` step);
//!   - `wait:500` — a pause in ms;
//!   - `move:x,y` — the mouse moves to a point of the Flux window opened last (points from its top
//!     left corner, as `click:`); `drag:x1,y1,x2,y2` — the left button goes down at the first point,
//!     drags to the second and goes up there (the editor's scrollbar, part 10.5);
//!   - `action:notifications_panel::Toggle` — dispatch an action (one without data) by name on the
//!     focused element, as the command palette does;
//!   - `ui:<plugin>/<window>/<element>` — a click on an element of a plugin's tool window (the
//!     event goes to the plugin as a click would send it: the mouse can't be fed); a tab of a
//!     window with tabs (API 0.5) — `ui:<plugin>/<window>/<key>/<element>`;
//!     `ui-submit:<plugin>/<window>/<element>=<text>` — ↵ in its text field with the text;
//!   - `debug-place:<file>:<line>` — the program being debugged stands at a line (from 1) of an open
//!     file, given by the end of its path; `:caller` after it — in a frame that called the one the
//!     program is in; `debug-place:none` — it stands nowhere;
//!     `debug-values:<line>=<text>` — what the variables of a line of the text in front hold, `*`
//!     at the end — changed since the last stop; several with `;` between them, `_` for a space,
//!     nothing — no values;
//!     `debug-refuse:<line>=<reason>` — the debugger doesn't take the breakpoint of that line;
//!     `debug-shift:<line>=<line>` — it takes it at another one; `debug-place:none` forgets both;
//!   - `agent-run:<n>/<what>,<what>` — the agent of the n-th live session (from 1; 1 without the number)
//!     runs just this now: `debug`, `debug-running`, `debug-building`, `debug-taken`, `tests`,
//!     `tests-failed`, `tests-unknown`, `tests-first`, `program`, `program-building`, `none`; after
//!     `@` — the place it stands at or its title, `_` for a space;
//!     `agent-ask:<n>/<card>[,stops][,once][,long][,vars][,unseen]` — it asks: `run`, `tests`,
//!     `launch`, `attach`, `evaluate`, `breakpoint`; the user's word is printed as `AGENT-ANSWER`. A
//!     chat that has read a web page is refused at once, for real;
//!     `agent-start:<n>/<name>` and `agent-debug:<n>/<name>` — it runs or debugs the configuration of
//!     that name; `agent-eval:<expression>` — it evaluates one in the debugging of the window;
//!   - `shot:name` — print `SHOT name` and wait for the window to be captured from outside;
//!   - `open-project:/path` — open a project as a recent project on the start screen opens it
//!     (`OpenProject`: this window or a new one, as the settings say — or asking);
//!   - `window:2` — send the next steps to the second Flux window (in the order of `cx.windows()`);
//!   - `region:RU` — the country check answers this country from now on (`fail` — it fails) and is
//!     asked at once (part «Флаг страны»; without the step a scenario is in Finland, unless
//!     `FLUX_REGION_FILE` says otherwise);
//!   - `app-terminate` — macOS asks Flux to quit, as Quit in the Dock or logging out does
//!     (`-[NSApplication terminate:]` from a run loop timer, outside gpui's tasks — the path of the
//!     system's Apple Event; part 10.5);
//!   - `click:x,y` — a left click at a point of the Flux window opened last, in points from its top
//!     left corner (a shot's pixels halved): mouse events posted to Flux's own event queue, so
//!     the window server and the background mode don't stand in the way (part 10.5);
//!     `right-click:x,y` — the same with the right button: a context menu (FluxGram part 5) —
//!     gpui's events to the scenario's window (AppKit's synthesized events carry no button);
//!     `shift-click:x,y` — a left click with ⇧ held, the same way (selecting a run of messages);
//!     `alt-click:x,y` — a left click with ⌥ held, the same way (turning a breakpoint off and on);
//!     `double-click:x,y` — two left clicks in a row, the same way (renaming a terminal's tab);
//!     `shift-drag:x1,y1,x2,y2` — a left-button drag with ⇧ held, the same way (the marquee of
//!     the Automations canvas);
//!     `press:x,y` and `release:x,y` — the left button only goes down, or only up, there: a click
//!     held for a moment with `wait:` between them, as a hand clicks — a link of a text (gpui's
//!     `InteractiveText`) takes the release only after a frame drawn since the press (FluxGram
//!     part 5);
//!   - `drag-files:x,y=/a,/b` — files from Finder dragged into the window to `x, y` (window pixels,
//!     as `click:`), and held there: gpui's `FileDropEvent::Entered` and `Pending`;
//!     `drop-files:x,y` — dropped there: the mouse up that `FileDropEvent::Submit` becomes, without
//!     its activating Flux (in the background the keyboard stays with the user's app), then
//!     `Exited`, as AppKit ends a drag;
//!   - `pinch:x,y=0.5` — a pinch on the trackpad at `x, y` (window points, as `click:`) that makes
//!     the picture 50 % larger (`-0.5` — half as large): gpui's `PinchEvent`s of a gesture, its
//!     magnification in steps a frame apart.
//!   - `scroll:x,y=-600*40` — the wheel at `x, y` (window points, as `click:`): 40 events of 600
//!     pixels each (negative — towards the start, up), a frame apart, as a fast trackpad flick
//!     (FluxGram part 1: the conversation's scrolling is measured with it); `=h600*4` — sideways
//!     (negative — left);
//!   - `mark:name` — a line `MARK name` in the output and in the frame log (`FLUX_SCENARIO_FRAMES`):
//!     the phases of a measurement (idle, scrolling) split the log.
//!   - `memory-report:<path>` — the memory report's text ([`crate::app::memory_report`]) written to
//!     the file, and next to it `<path>.regions`: the process's memory regions summed by tag (macOS),
//!     to check the report against `footprint` and `vmmap` taken at the same moment. A line
//!     `MEMORY-REPORT <path> <ms>` once it is written.
//!   - `hub:<call>` — a call of Claude for remote work (API 0.6, [`crate::agents::hub`]) as a plugin
//!     makes it; the reply is printed as `HUB <call> <reply>` (one that takes a while — the limits'
//!     probe, a rollback, a new session's window — when it comes): `hub:sessions`,
//!     `hub:transcript:<n>:<count>`, `hub:send:<n>:<text>`, `hub:answer:<n>:allow[:<choice>]`,
//!     `…:deny[:<text>]`, `…:1,2/3` (the options of each question, from 1), `…:plan-edits`,
//!     `…:plan-ask`, `…:keep:<text>`, `hub:interrupt:<n>`, `hub:mode:<n>:ask|edits|plan|bypass`,
//!     `hub:rename:<n>:<title>`, `hub:close:<n>`,
//!     `hub:new:<project folder>:<prompt>`, `hub:diff:<n>[:<turn>]`,
//!     `hub:check-rollback:<n>[:<turn>]`, `hub:rollback:<n>[:<turn>]`, `hub:limits`,
//!     `hub:region[:again]`, `hub:projects`, `hub:awake:off|always|power`, `hub:system`,
//!     `hub:action:<n>:<plugin>/<action>` (the plugin's action at the session in the console, as
//!     its menu runs it — «Continue in Telegram»). `<n>` —
//!     the n-th session of `hub:sessions` (from 1) or an id; `+` in a text is a space.
//!     `FLUX_HUB_LOG=<file>` — every event the hub posts goes there as a line.
//!
//!   `FLUX_SCENARIO_PASTEBOARD=<name>` (gpui, Flux's patch) — the clipboard is the macOS pasteboard
//!   of that name instead of the general one: a scenario copies and pastes without touching the
//!   user's clipboard; a helper puts files on it as Finder does, or reads what Flux put there.
//!
//!   `END` is printed after the last step. Steps go to the window opened last (or brought forward
//!   by opening its project again), unless `window:N` says otherwise.
//! - `FLUX_ANSWERS=0,1` — dialogs answer by themselves: button numbers in order (the index in
//!   `Dialog::buttons`); when the answers run out, the last button (usually Cancel). Each dialog
//!   prints `PROMPT question -> answer` and a `SHOT prompt-N` marker, and stays on screen with the
//!   chosen button focused for the screenshot.
//! - `FLUX_SCENARIO_BACKGROUND=1` — Flux doesn't make itself the active app ([`background`]), its
//!   window never becomes the key window ([`window_options`]) and lets the mouse through
//!   ([`let_the_mouse_through`]): the keys the user types, their clicks and scrolls keep going to
//!   the app they work in.
//! - `FLUX_SCENARIO_FINDER=1` — without a folder in the arguments, Flux starts as from the Dock or
//!   the Finder (no project from the current directory): it reopens the projects open when it quit
//!   (`FLUX_PROJECTS_FILE`).
//! - `FLUX_SCENARIO_TITLE_BAR=windows` — the title bars are Windows' (part 10.9): the menu button
//!   (`action:workspace::ShowMainMenu` opens Windows' menu), the window buttons, and closing the
//!   last window quits ([`windows_title_bar`]); a headless shot then has no traffic lights painted
//!   in. macOS still has its own buttons where the menu button is: a `click:` there closes.
//! - `FLUX_SCENARIO_HEADLESS=1` (the harness sets it when the screen is locked) — Flux draws the
//!   frames itself on a timer and saves each `shot:` as `<FLUX_SCENARIO_OUT>/<name>-<window id>.png`,
//!   rendered offscreen ([`headless`]): a locked screen stops gpui's display link and the window
//!   server won't capture windows. A window is drawn only when something changed in it, as with the
//!   display link. With `FLUX_SCENARIO_BACKGROUND` too, the windows are transparent: the user sees
//!   nothing of the scenario.
//! - `FLUX_SCENARIO_FRAMES=<file>` — every frame a window draws (the display link's or the headless
//!   timer's) goes there as a line `<ms since start>\t<window>\t<draw µs>`, and `mark:` steps add
//!   `MARK <name>` lines: frames drawn while idle and the time a frame takes to lay out and paint,
//!   measured (FluxGram part 1; gpui's `observe_frames`, Flux's patch).
//!
//! File picker dialogs (Cmd+O, "Save As") are system panels, and the auto-responder doesn't replace
//! them. The screenshot harness is `scripts/ui-scenario.sh`.
//!
//! The scenario window is above all other windows ([`window_options`]): gpui doesn't redraw a
//! window covered by another app, and the screenshots would come out stale while the author works
//! alongside.

/// The structs, one per file.
mod structs {
    pub(super) mod gallery_preview;
    pub(super) mod point;
    pub(super) mod rect;
}
/// The code: AppKit's points, the scenario's windows, AppKit's calls, running the steps, the
/// pointer's steps, the headless frames and shots, the dialogs' answers, the automations', the
/// memory report's and the hub's steps.
mod implementations {
    pub(super) mod agent_steps;
    pub(super) mod appkit_calls;
    pub(super) mod debug_steps;
    pub(super) mod dialog_answers;
    pub(super) mod flows_steps;
    pub(super) mod gallery_step;
    pub(super) mod headless;
    pub(super) mod hub_steps;
    pub(super) mod memory_report_step;
    mod point;
    pub(super) mod pointer_steps;
    mod rect;
    pub(super) mod scenario_windows;
    pub(super) mod steps;
}

use implementations::agent_steps::agent_step;
use implementations::appkit_calls::{
    keep_panels_off_the_keyboard, let_the_mouse_through, native_k, post_click, post_mouse,
    request_terminate,
};
use implementations::debug_steps::debug_step;
use implementations::dialog_answers::{ANSWERS, SHOT_PAUSE, auto_prompt};
use implementations::flows_steps::flows_step;
use implementations::gallery_step::gallery_step;
pub(crate) use implementations::gallery_step::{active_gallery, active_standalone};
pub use implementations::headless::headless;
use implementations::headless::pump_frames;
use implementations::headless::{HEADLESS_FRAME, capture_later, frame_log};
use implementations::hub_steps::hub_step;
use implementations::memory_report_step::memory_report_step;
use implementations::pointer_steps::{
    drag_files, drop_files, pinch_at, pointer_step, scroll_at, shift_drag,
};
use implementations::scenario_windows::TARGET;
pub use implementations::scenario_windows::background;
pub use implementations::scenario_windows::launched_from_finder;
pub use implementations::scenario_windows::target;
pub use implementations::scenario_windows::window_opened;
pub use implementations::scenario_windows::window_options;
pub use implementations::scenario_windows::windows_title_bar;
use implementations::steps::STEP_PAUSE;
use implementations::steps::current_target;
pub use implementations::steps::run;
use implementations::steps::window_point;
use structs::point::Point;
use structs::rect::Rect;
