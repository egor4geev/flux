use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Focusable, MouseButton, SharedString, TextRun, Window, div, px,
};

use super::crumbs::crumbs;
use super::fitting::left_out;
use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::workspace::areas::TabArea;
use crate::workspace::path_bar::Crumb;
use crate::workspace::{TabItem, Workspace};

const HEIGHT: f32 = 30.;

/// The line's text starts under the names of the tabs.
const INSET: f32 = 16.;

const GAP: f32 = 6.;

const ICON: f32 = 12.;

/// Around a folder's name, for its highlight under the pointer.
const NAME_INSET: f32 = 2.;

/// What the "›" after a folder takes, with the gaps.
const STEP: f32 = ICON + 2. * GAP;

fn text_width(text: &str, window: &Window) -> f32 {
    let style = window.text_style();
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(text.to_string());
    let line = window
        .text_system()
        .shape_line(text, px(theme::TEXT_SM), &[run], None);
    f32::from(line.width)
}

/// The path the tab in sight has a line for: a document's, a picture's, a file's with its changes.
fn path_of(item: &TabItem, cx: &App) -> Option<PathBuf> {
    match item {
        TabItem::Editor(editor) => editor.read(cx).document().path().map(Path::to_path_buf),
        TabItem::Image(view) => view.read(cx).path().map(Path::to_path_buf),
        TabItem::Diff(view) => Some(view.read(cx).path().to_path_buf()),
        _ => None,
    }
}

fn separator(ui: UiColors) -> gpui::Svg {
    icon(IconName::ChevronRight, ui.text_muted).size(px(ICON))
}

impl Workspace {
    /// The line of an area `width` wide with the tab `item` in sight; `trailing` stands at its right
    /// end, and with the path turned off the line is there for it alone.
    pub(in crate::workspace) fn path_bar(
        &self,
        area: TabArea,
        item: &TabItem,
        trailing: Option<AnyElement>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let path = settings::panels(cx)
            .breadcrumbs
            .then(|| path_of(item, cx))
            .flatten();
        if path.is_none() && trailing.is_none() {
            return None;
        }
        let ui = Theme::ui(cx);
        let has_trailing = trailing.is_some();
        let line = div()
            .flex_none()
            .h(px(HEIGHT))
            .px(px(INSET))
            .flex()
            .items_center()
            .gap(px(GAP))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted);
        let line = match &path {
            Some(path) => self.path_parts(line, area, path, has_trailing, window, cx),
            None => line,
        };
        Some(line.when_some(trailing, |line, trailing| {
            line.child(div().flex_1())
                .child(div().flex_none().child(trailing))
        }))
    }

    fn path_parts(
        &self,
        line: gpui::Div,
        area: TabArea,
        path: &Path,
        has_trailing: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let ui = Theme::ui(cx);
        let home = flux_platform::paths::home();
        let crumbs = crumbs(path, self.root(), home.as_deref());
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        // The strip above is as wide as the line; before the first frame everything shows.
        let strip = f32::from(self.tab_strip.of(area).scroll.bounds().size.width);
        let taken = 2. * INSET + ICON + GAP + text_width(&name, window);
        let room = match strip {
            0. => f32::INFINITY,
            // Room for what stands at the right end.
            strip if has_trailing => strip - taken - 100.,
            strip => strip - taken,
        };
        let widths: Vec<f32> = crumbs
            .iter()
            .map(|crumb| text_width(&crumb.name, window) + 2. * NAME_INSET + STEP)
            .collect();
        let hidden = left_out(&widths, text_width("…", window) + STEP, room);
        let skipped: String = crumbs[hidden.clone()]
            .iter()
            .map(|crumb| crumb.name.as_str())
            .collect::<Vec<_>>()
            .join(std::path::MAIN_SEPARATOR_STR);
        let mut line = line;
        for (index, crumb) in crumbs.iter().enumerate() {
            if index == hidden.start && !hidden.is_empty() {
                let dots = div()
                    .id("path-skipped")
                    .flex_none()
                    .child("…")
                    .tooltip(ui::tooltip(skipped.clone(), None));
                line = line.child(dots).child(separator(ui));
            }
            if !hidden.contains(&index) {
                line = line
                    .child(self.folder(index, crumb, ui, cx))
                    .child(separator(ui));
            }
        }
        line.child(file_icon(&name, &ui).render().size(px(ICON)).flex_none())
            .child(div().min_w_0().truncate().child(name))
    }

    /// A folder: a click shows it in the tree, if the window has one and the folder is in it.
    fn folder(
        &self,
        index: usize,
        crumb: &Crumb,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let dir = crumb.dir.clone().filter(|_| self.tree_panel().is_some());
        div()
            .id(("path-folder", index))
            .flex_none()
            .px(px(NAME_INSET))
            .py_0p5()
            .rounded(px(ui::RADIUS_SM))
            .child(crumb.name.clone())
            .when_some(dir, |folder, dir| {
                folder
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                    .on_mouse_down(MouseButton::Left, ui::keep_focus)
                    .tooltip(ui::tooltip(tr("Show in Project Tree"), None))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_folder_in_tree(&dir, window, cx)
                    }))
            })
    }

    /// Shows a folder in the project's tree, with the keyboard there.
    fn show_folder_in_tree(&mut self, dir: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.tree_panel() else {
            return;
        };
        self.left.uncover_tree();
        self.left.set_tree(true);
        panel.update(cx, |panel, cx| panel.reveal(dir, cx));
        window.focus(&panel.focus_handle(cx));
        cx.notify();
    }
}
