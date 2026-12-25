//! The two versions of a picture side by side: the old one out of the repository, the new one from
//! the file or out of the repository too.

use flux_git::{BlobReader, FileStatus};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Window, div, px};

use crate::api::DiffSide;
use crate::model::diff::{PictureVersion, Side};
use crate::ui::diff::{DiffView, PictureSide, Pictures, hatch};
use flux_base::theme::Theme;
use flux_media_ui::image_view::{ImageSource, ImageView, is_image, is_svg};

impl Pictures {
    fn side(&mut self, side: Side) -> &mut PictureSide {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }
}

impl PictureSide {
    fn is_missing(&self) -> bool {
        self.version == Some(PictureVersion::Missing)
    }
}

impl DiffView {
    /// Whether the file's versions are shown as pictures. An SVG is a text, and so is what an agent
    /// or a plugin proposes.
    pub(in crate::ui::diff) fn is_picture(&self) -> bool {
        let of_texts = self.proposal.is_some()
            || self.compare.as_ref().is_some_and(|compare| {
                let kept = |side: &DiffSide| matches!(side, DiffSide::Text { text: Some(_), .. });
                kept(&compare.left) || kept(&compare.right)
            });
        !of_texts && is_image(&self.path) && !is_svg(&self.path)
    }

    /// The pictures in sight (the memory report, the changes on disk).
    pub fn image_views(&self) -> impl Iterator<Item = &Entity<ImageView>> {
        let sides = [&self.pictures.left, &self.pictures.right];
        sides.into_iter().filter_map(|side| side.view.as_ref())
    }

    /// Which of a picture's versions are there, the left one first.
    pub(in crate::ui::diff) fn pictures_there(&self) -> (bool, bool) {
        let Pictures { left, right } = &self.pictures;
        (!left.is_missing(), !right.is_missing())
    }

    /// Shows the versions there are now: one is read again when HEAD moved, the file's own picture
    /// when it was written since.
    pub(in crate::ui::diff) fn load_pictures(&mut self, cx: &mut Context<Self>) {
        if !self.is_picture() {
            return;
        }
        for side in [Side::Left, Side::Right] {
            if let Some(version) = self.picture_version(side, cx) {
                self.load_picture(side, version, cx);
            }
        }
    }

    /// Which picture a side shows; `None` — not known until the repository's status is.
    fn picture_version(&self, side: Side, cx: &Context<Self>) -> Option<PictureVersion> {
        let compared = self.compare.as_ref().map(|compare| match side {
            Side::Left => (compare.repo, &compare.left),
            Side::Right => (compare.repo, &compare.right),
        });
        let file = || match self.path.exists() {
            true => PictureVersion::File(self.path.clone()),
            false => PictureVersion::Missing,
        };
        match (compared, side) {
            (Some((repo, DiffSide::Revision { rev, path, .. })), _) => {
                Some(PictureVersion::Revision {
                    repo,
                    rev: rev.clone(),
                    path: path.clone(),
                })
            }
            (Some((_, DiffSide::Text { .. })), _) => Some(PictureVersion::Missing),
            (Some((_, DiffSide::WorkingCopy)), _) | (None, Side::Right) => Some(file()),
            (None, Side::Left) => self.head_picture(cx),
        }
    }

    /// The version of the last commit, by its hash: another one is another picture.
    fn head_picture(&self, cx: &Context<Self>) -> Option<PictureVersion> {
        let git = self.git.read(cx);
        let status = git.status_of(&self.key);
        if matches!(status, Some(FileStatus::Untracked | FileStatus::Added)) {
            return Some(PictureVersion::Missing);
        }
        let repo = git.repo_index(&self.key)?;
        Some(PictureVersion::Revision {
            repo,
            rev: git.repos()[repo].status.branch.oid.clone()?,
            path: git.head_path(&self.key)?,
        })
    }

    fn load_picture(&mut self, side: Side, version: PictureVersion, cx: &mut Context<Self>) {
        let shown = self.pictures.side(side);
        if shown.version.as_ref() == Some(&version) {
            if let Some(view) = shown.view.clone() {
                view.update(cx, |view, cx| view.reload_if_changed(cx));
            }
            return;
        }
        shown.version = Some(version.clone());
        shown.reading = None;
        match version {
            PictureVersion::Missing => shown.view = None,
            PictureVersion::File(path) => self.show_picture(side, ImageSource::File(path), cx),
            PictureVersion::Revision { repo, rev, path } => {
                let read = self.git.update(cx, |git, cx| {
                    git.read(repo, cx, move |repo| {
                        BlobReader::new(repo).read(&rev, &path)
                    })
                });
                let reading = cx.spawn(async move |this, cx| {
                    let content = read.await.ok().flatten();
                    this.update(cx, |this, cx| this.picture_read(side, content, cx))
                        .ok();
                });
                self.pictures.side(side).reading = Some(reading);
            }
        }
        cx.notify();
    }

    /// A version came out of the repository; `None` — the file wasn't there.
    fn picture_read(&mut self, side: Side, content: Option<Vec<u8>>, cx: &mut Context<Self>) {
        let Some(content) = content else {
            let shown = self.pictures.side(side);
            shown.version = Some(PictureVersion::Missing);
            shown.view = None;
            return cx.notify();
        };
        let source = ImageSource::Bytes {
            name: self.file_name(),
            media_type: String::new(),
            data: content.into(),
        };
        self.show_picture(side, source, cx);
    }

    fn show_picture(&mut self, side: Side, source: ImageSource, cx: &mut Context<Self>) {
        self.pictures.side(side).view = Some(cx.new(|cx| ImageView::side(source, cx)));
        cx.notify();
    }

    pub(in crate::ui::diff) fn render_pictures(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let pane = |side: &PictureSide| {
            let missing = side.is_missing();
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .when(missing, |pane| pane.bg(hatch(&ui, window)))
                .children(side.view.clone())
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(pane(&self.pictures.left))
            .child(div().flex_none().w(px(1.)).h_full().bg(ui.divider))
            .child(pane(&self.pictures.right))
            .into_any_element()
    }
}
