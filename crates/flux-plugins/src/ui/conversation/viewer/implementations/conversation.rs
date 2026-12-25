use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{MessagePart, VideoKind};
use gpui::{Context, Window};

use crate::media::image_popup::{self, MediaAbout, MediaItem, VideoItem};
use crate::media::image_view::ImageSource;
use crate::model::conversation::media::who;
use crate::model::conversation::view::{
    day_label, local_seconds, message_clock, message_text, unix_now,
};
use crate::services::conversation::view::blurred_preview;
use crate::ui::conversation::view::Conversation;
use crate::ui::conversation::viewer::{Viewer, WaitingViewer};

impl Conversation {
    /// Who showed the message's pictures, when and with what words: the line under them in the
    /// viewer.
    fn about_media(&self, message: &str) -> MediaAbout {
        let Some(message) = self.messages.get(message) else {
            return MediaAbout::default();
        };
        let day = day_label(local_seconds(message.date), local_seconds(unix_now()));
        MediaAbout {
            who: who(self.title.as_ref(), &self.messages, &message.id),
            when: format!("{day}, {}", message_clock(message)).into(),
            text: message_text(message).replace('\n', " ").into(),
        }
    }

    /// A click on a picture: Flux's viewer with the conversation's pictures. One whose full size
    /// isn't there yet opens at once on what is there — its file, else its preview made as large
    /// as the picture and blurred — with a spinner, and the plugin downloads the full size
    /// (`part-clicked`): the viewer swaps to it when the message comes with it
    /// ([`Self::update_viewer`]). A video's (`play`) goes to the plugin: it plays it, and so does
    /// an advertisement's picture (part 5): it opens the sponsor's page.
    pub(in crate::ui::conversation) fn click_picture(
        &mut self,
        message: &str,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .messages
            .get(message)
            .is_some_and(|message| message.sponsored.is_some())
        {
            return self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        let (mut pictures, mut about) = (Vec::new(), Vec::new());
        let mut clicked = None;
        let mut preview = None;
        for id in &self.order {
            for (ix, spec) in self.messages[id].parts.iter().enumerate() {
                let spec = match spec {
                    MessagePart::Image(spec) | MessagePart::Sticker(spec) => spec,
                    // The downloaded videos and GIFs among them (part 4): the viewer plays them.
                    MessagePart::Video(video) if video.kind != VideoKind::Round => {
                        if let Some(path) = self.allowed_path(video.path.as_ref(), cx) {
                            let poster = self
                                .allowed_path(video.poster.path.as_ref(), cx)
                                .map(ImageSource::File);
                            pictures.push(MediaItem::Video(VideoItem {
                                path: Some(path),
                                poster,
                                duration: video.duration,
                                gif: video.kind == VideoKind::Gif,
                            }));
                            about.push(self.about_media(id));
                        }
                        continue;
                    }
                    _ => continue,
                };
                if spec.play {
                    continue;
                }
                let this = id == message && ix == part;
                let full = self.allowed_path(spec.full.as_ref(), cx);
                let path = self.allowed_path(spec.path.as_ref(), cx);
                let source = match (full.clone().or(path.clone()), &spec.preview) {
                    (Some(path), _) => ImageSource::File(path),
                    (None, Some(bytes)) if this => {
                        preview = Some((bytes.clone(), spec.width, spec.height));
                        image_popup::conversation_picture(
                            pictures.len(),
                            "image/jpeg",
                            bytes.as_slice().into(),
                        )
                    }
                    _ => continue,
                };
                if this {
                    clicked = Some((pictures.len(), full.is_none(), path.is_some()));
                }
                pictures.push(MediaItem::Picture(source));
                about.push(self.about_media(id));
            }
        }
        let Some((index, waiting, shows_path)) = clicked else {
            return self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        };
        if waiting {
            self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        let viewer = waiting.then(|| (message.to_string(), part, shows_path));
        let Some((bytes, width, height)) = preview else {
            return self.open_viewer((pictures, about), index, viewer, window, cx);
        };
        // Only the preview: made large and blurred off the window's thread, then the viewer opens.
        let blurred = cx
            .background_executor()
            .spawn(async move { blurred_preview(&bytes, width, height) });
        cx.spawn_in(window, async move |this, cx| {
            let blurred = blurred.await;
            this.update_in(cx, |this, window, cx| {
                if let Some(data) = blurred {
                    pictures[index] = MediaItem::Picture(image_popup::conversation_picture(
                        index,
                        "image/jpeg",
                        data.into(),
                    ));
                }
                this.open_viewer((pictures, about), index, viewer, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Opens the viewer on the `index`th of the pictures and videos, with who showed each;
    /// `waiting` — that picture's full size is on the way (the message, the part, whether its file
    /// is shown): a spinner until it comes.
    fn open_viewer(
        &mut self,
        (pictures, about): (Vec<MediaItem>, Vec<MediaAbout>),
        index: usize,
        waiting: Option<(String, usize, bool)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let popup = image_popup::show_media(pictures, index, window, cx);
        if let Some(popup) = &popup {
            popup.update(cx, |popup, cx| popup.set_about(about, cx));
        }
        let Some((message, part, shows_path)) = waiting else {
            return;
        };
        if let Some(popup) = popup {
            popup.update(cx, |popup, cx| popup.set_loading(index, true, cx));
            self.viewer = Some(Viewer {
                popup: popup.downgrade(),
                message,
                part,
                index,
                shows_path,
            });
            // The full size may have come while the preview was made.
            self.update_viewer(cx);
        }
    }

    /// Messages were put: the viewer waiting for a picture's full size swaps to it (to its file
    /// while the full size is still on the way).
    pub(in crate::ui::conversation) fn update_viewer(&mut self, cx: &mut Context<Self>) {
        let Some(viewer) = &self.viewer else {
            return;
        };
        let Some(popup) = viewer.popup.upgrade() else {
            self.viewer = None;
            return;
        };
        let spec = match self
            .messages
            .get(&viewer.message)
            .and_then(|message| message.parts.get(viewer.part))
        {
            Some(MessagePart::Image(spec) | MessagePart::Sticker(spec)) => spec.clone(),
            _ => return,
        };
        let index = viewer.index;
        if let Some(full) = self.allowed_path(spec.full.as_ref(), cx) {
            popup.update(cx, |popup, cx| {
                popup.replace_picture(index, ImageSource::File(full), cx);
                popup.set_loading(index, false, cx);
            });
            self.viewer = None;
        } else if !viewer.shows_path
            && let Some(path) = self.allowed_path(spec.path.as_ref(), cx)
        {
            popup.update(cx, |popup, cx| {
                popup.replace_picture(index, ImageSource::File(path), cx)
            });
            if let Some(viewer) = &mut self.viewer {
                viewer.shows_path = true;
            }
        }
    }

    /// Opens the media viewer on a video or a GIF among the feed's pictures and videos; one not
    /// downloaded opens at once on its poster with a spinner, the plugin downloads it, and the
    /// viewer plays it when it comes ([`Self::media_put`]).
    pub(in crate::ui::conversation) fn open_media_viewer(
        &mut self,
        message: &str,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (mut items, mut about) = (Vec::new(), Vec::new());
        let mut clicked = None;
        for id in &self.order {
            for (index, found) in self.messages[id].parts.iter().enumerate() {
                let this = id == message && index == part;
                let item = match found {
                    MessagePart::Image(spec) if !spec.play => {
                        let full = self.allowed_path(spec.full.as_ref(), cx);
                        let path = self.allowed_path(spec.path.as_ref(), cx);
                        match full.or(path) {
                            Some(path) => MediaItem::Picture(ImageSource::File(path)),
                            None => continue,
                        }
                    }
                    MessagePart::Video(spec) if spec.kind != VideoKind::Round => {
                        let path = self.media.allowed(spec.path.as_deref(), cx);
                        if path.is_none() && !this {
                            continue;
                        }
                        MediaItem::Video(VideoItem {
                            path,
                            poster: self
                                .allowed_path(spec.poster.path.as_ref(), cx)
                                .map(ImageSource::File),
                            duration: spec.duration,
                            gif: spec.kind == VideoKind::Gif,
                        })
                    }
                    _ => continue,
                };
                if this {
                    clicked = Some(items.len());
                }
                items.push(item);
                about.push(self.about_media(id));
            }
        }
        let Some(index) = clicked else {
            return;
        };
        let waiting = matches!(&items[index], MediaItem::Video(video) if video.path.is_none());
        if waiting {
            self.emit(UiEvent::PartClicked((message.to_string(), part as u32)), cx);
        }
        self.give_sound_away(cx);
        let popup = image_popup::show_media(items, index, window, cx);
        if let Some(popup) = &popup {
            popup.update(cx, |popup, cx| popup.set_about(about, cx));
        }
        self.media.viewer = match (waiting, popup) {
            (true, Some(popup)) => {
                popup.update(cx, |popup, cx| popup.set_loading(index, true, cx));
                Some(WaitingViewer {
                    popup: popup.downgrade(),
                    message: message.to_string(),
                    part,
                    index,
                })
            }
            _ => None,
        };
        cx.notify();
    }
}
