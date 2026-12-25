//! The unified view: one text — unchanged lines once, a block's old lines, then its new ones — with
//! the numbers of both versions in a gutter of its own.

use std::rc::Rc;

use flux_core::Document;
use flux_git::Hunk;
use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div};

use crate::Editor;
use crate::element::Shown;
use crate::model::diff::{Fold, build_unified};
use crate::ui::diff::{DiffView, UnifiedGutter, replace_text};
use flux_base::theme::Theme;

impl DiffView {
    /// The unified text's editor follows the latest model.
    pub(in crate::ui::diff) fn ensure_unified(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model.clone() else {
            return;
        };
        if self
            .unified_text
            .as_ref()
            .is_some_and(|(built, _)| Rc::ptr_eq(built, &model))
        {
            return;
        }
        let unified = Rc::new(build_unified(&model.base, &model.text, &model.hunks));
        match &self.unified_editor {
            Some(editor) => replace_text(editor, &unified.text, cx),
            None => {
                let path = self.path.clone();
                let text = unified.text.clone();
                self.unified_editor = Some(cx.new(|cx| {
                    let mut editor = Editor::new(Document::from_text(&text), window, cx);
                    editor.set_highlight_path(&path, cx);
                    editor.read_only = true;
                    // No gutter of its own: the viewer draws both versions' line numbers.
                    editor.message = Some(SharedString::default());
                    editor
                }));
            }
        }
        self.unified_text = Some((model, unified));
    }

    /// How wide the unified text's gutter is.
    pub(in crate::ui::diff) fn unified_gutter_width(&self) -> f32 {
        let model = self.unified_text.as_ref().map(|(model, _)| model);
        model.map_or(0., |model| {
            UnifiedGutter::width(UnifiedGutter::column(model))
        })
    }

    pub(in crate::ui::diff) fn render_unified(
        &self,
        shown: (Vec<Hunk>, Vec<Fold>),
        cx: &Context<Self>,
    ) -> AnyElement {
        let (Some(editor), Some((model, unified))) = (&self.unified_editor, &self.unified_text)
        else {
            return div().flex_1().into_any_element();
        };
        let gutter = UnifiedGutter {
            editor: editor.clone(),
            unified: unified.clone(),
            column: UnifiedGutter::column(model),
            current: self.current,
            left_out: self.left_out(model, cx),
            ui: Theme::ui(cx),
        };
        let text = Shown::new(
            editor.clone(),
            Some(cx.entity_id()),
            editor.clone().into_any_element(),
        );
        // The gutter comes after the text: it is drawn by the rows the text has in this frame.
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row_reverse()
            .child(self.render_rows(shown, cx))
            .child(div().flex_1().min_w_0().h_full().child(text))
            .child(gutter.render())
            .child(self.render_overlay(cx))
            .into_any_element()
    }
}
