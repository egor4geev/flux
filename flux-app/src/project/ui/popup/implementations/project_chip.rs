use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, FontWeight, MouseButton, Pixels, Window, WindowId, div, point, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::notifications::Notification;
use crate::base::theme::Theme;
use crate::frame::start_screen::display_name;
use crate::i18n::{tr, trf};
use crate::project::ui::popup::{ProjectPopup, WIDTH, projects_of};
use crate::workspace::{self, Workspace};

/// Where the popup goes under the chip.
const CHIP_GAP: f32 = 4.;

thread_local! {
    /// The project chip of each window, as last drawn: the palette's Recent Projects opens the
    /// popup under it too.
    static CHIPS: RefCell<HashMap<WindowId, Bounds<Pixels>>> = RefCell::new(HashMap::new());
}

/// Opens the popup under the project chip (or closes it, when open).
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let projects = projects_of(workspace, window, cx);
    let this = cx.weak_entity();
    let anchor = CHIPS
        .with_borrow(|chips| chips.get(&window.window_handle().window_id()).copied())
        .map(|chip| point(chip.left(), chip.bottom() + px(CHIP_GAP)))
        .unwrap_or_else(|| crate::base::popup::window_middle(window, WIDTH));
    workspace.toggle_modal(window, cx, move |_, cx| {
        ProjectPopup::new(this, projects, cx)
    });
    // A second click closed the popup: then there is nothing to place.
    workspace.anchor_modal(anchor);
}

/// The project in the title bar: its folder, its name and ▾; a press opens the popup under it (as
/// a macOS pop-up button), a press while it is open closes it. A window without a project shows
/// «Open Folder…» in its place, opening the same popup. `label_width` — the longest name; `None` —
/// the icon alone.
pub fn project_chip(
    workspace: &Workspace,
    label_width: Option<f32>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let (glyph, label, tooltip, named) = match workspace.root() {
        Some(root) => (IconName::Project, display_name(root), tilde(root), true),
        None => (
            IconName::FolderPlus,
            tr("Open Folder…").to_string(),
            tr("Recent Projects").to_string(),
            false,
        ),
    };
    let was_open = Rc::new(Cell::new(false));
    let this = cx.weak_entity();
    let chip = div()
        .id("title-project")
        .flex()
        .items_center()
        .gap_1p5()
        .h(px(28.))
        .whitespace_nowrap()
        .pl_2()
        .pr_1p5()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .when(named, |chip| chip.hover(move |style| style.bg(ui.hover)))
        .when(!named, |chip| {
            chip.text_color(ui.text_muted)
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        })
        .active(crate::base::motion::press)
        .tooltip(ui::tooltip(tooltip, None))
        // A press while the popup is open only closes it (the popup's own "click outside"): the
        // capture phase sees the popup before it goes.
        .capture_any_mouse_down({
            let (was_open, this) = (was_open.clone(), this.clone());
            move |_, _, cx| {
                let open = this
                    .upgrade()
                    .is_some_and(|workspace| workspace.read(cx).modal_is::<ProjectPopup>());
                was_open.set(open);
            }
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            if was_open.get() {
                return;
            }
            this.update(cx, |workspace, cx| open(workspace, window, cx))
                .ok();
        })
        .child(icon(glyph, ui.text_muted).size(px(15.)))
        .children(label_width.map(|width| {
            div()
                .max_w(px(width))
                .truncate()
                .when(named, |name| {
                    name.font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                })
                .child(label)
        }))
        .child(icon(IconName::ChevronDown, ui.dim).size(px(10.)));
    div()
        .flex_none()
        // The chip's place on screen, for the popup to open right under it.
        .on_children_prepainted(|children, window, _| {
            if let Some(bounds) = children.first() {
                let id = window.window_handle().window_id();
                CHIPS.with_borrow_mut(|chips| chips.insert(id, *bounds));
            }
        })
        .child(chip)
        .into_any_element()
}

/// ⌥↵ / ⌥-click: the project in a new window, whatever the settings say. A window that has it
/// comes forward instead, as with any opening.
pub(in crate::project::ui::popup) fn open_in_new_window(
    workspace: &mut Workspace,
    path: PathBuf,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let root = flux_platform::path_style::canonicalize(&path).unwrap_or(path);
    if !root.is_dir() {
        // A folder from the recent list may have disappeared since.
        let message = trf("Folder not found: {0}", &[&tilde(&root)]);
        return workspace.notify(Notification::warning(message), cx);
    }
    if workspace
        .root()
        .is_some_and(|open| flux_platform::same_path(open, &root))
    {
        return;
    }
    let this = window.window_handle().window_id();
    let other = cx
        .windows()
        .into_iter()
        .filter(|handle| handle.window_id() != this)
        .filter_map(|handle| handle.downcast::<Workspace>())
        .find(|handle| {
            handle.read(cx).is_ok_and(|other| {
                other
                    .root()
                    .is_some_and(|open| flux_platform::same_path(open, &root))
            })
        });
    if let Some(handle) = other {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .ok();
        #[cfg(feature = "scenario")]
        crate::app::scenario::target(handle.into());
        return;
    }
    workspace::open_project_window(root, Vec::new(), Some(window.bounds()), cx);
}
