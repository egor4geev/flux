use crate::base::{
    notifications::Notification,
    theme::{Appearance, Theme},
};
use crate::i18n::tr;
use crate::workspace::{
    Workspace,
    library::{Library, LibraryView},
};
use flux_board::{
    GalleryEvent, StandaloneChatTarget as Target, StandaloneEvent, gallery::BoardGallery,
    standalone::StandaloneBoard,
};
use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, Window, div, prelude::*,
};

impl LibraryView {
    pub(in crate::workspace) fn open(&self) -> bool {
        self.gallery.is_some() || self.standalone.is_some()
    }
    pub(in crate::workspace) fn standalone(&self) -> Option<AnyElement> {
        self.standalone
            .clone()
            .map(IntoElement::into_any_element)
            .or_else(|| {
                self.closing_standalone
                    .clone()
                    .map(|view| flux_base::motion::inert(view).into_any_element())
            })
    }
    pub(in crate::workspace) fn gallery(&self) -> Option<AnyElement> {
        self.gallery.as_ref().map(|view| {
            div()
                .absolute()
                .inset_0()
                .child(view.clone())
                .into_any_element()
        })
    }
}

impl Workspace {
    pub(in crate::workspace) fn toggle_library(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.close_library(win, cx) {
            return;
        }
        self.uncover(win, cx);
        self.close_board(cx);
        if cx.global::<Library>().failed {
            self.notify(Notification::error(tr("Couldn’t open the board")), cx);
        }
        let boards = self.saved_board_summaries(cx);
        let loader = Library::loader(cx);
        let view = cx.new(|cx| BoardGallery::new(boards, loader, win, cx));
        view.update(cx, |v, cx| v.set_current_project(self.root.clone(), cx));
        win.focus(&view.read(cx).focus_handle(cx));
        self.library.gallery_sub = Some(cx.subscribe_in(&view, win, Self::gallery_event));
        self.library.gallery = Some(view);
        self.sync_covered(cx);
        cx.notify();
    }

    pub(in crate::workspace) fn close_library(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.library.open() {
            return false;
        }
        self.leave_standalone();
        self.library.gallery_sub = None;
        self.library.gallery = None;
        // An external navigation drops the gallery and its Undo timer together.
        if let Some(id) = self.library.pending_delete.take() {
            self.delete_saved(id, cx);
        }
        self.sync_covered(cx);
        self.focus_active(win, cx);
        cx.notify();
        true
    }

    pub(in crate::workspace::library) fn reload_gallery(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.library.gallery.clone() {
            let boards = self.saved_board_summaries(cx);
            view.update(cx, |v, cx| v.set_boards(boards, cx));
        }
        cx.notify();
    }

    fn delete_saved(&self, id: String, cx: &mut Context<Self>) {
        flux_board::BoardPermissionsStore::open_default().forget_scope(
            &flux_board::BoardPermissionScope::Saved {
                saved_board_id: id.clone(),
            },
        );
        self.change_library(false, move |store| store.delete(&id), cx);
    }

    fn gallery_event(
        &mut self,
        view: &Entity<BoardGallery>,
        event: &GalleryEvent,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library.gallery.as_ref() != Some(view) {
            return;
        }
        match event.clone() {
            GalleryEvent::Close => {
                self.close_library(win, cx);
            }
            GalleryEvent::MarkOpened { id } => Library::mark(id, cx),
            GalleryEvent::ScheduleDelete { id } => self.library.pending_delete = Some(id),
            GalleryEvent::CancelDelete { id } => {
                if self.library.pending_delete.as_ref() == Some(&id) {
                    self.library.pending_delete = None;
                }
            }
            GalleryEvent::CommitDelete { id } => {
                if self.library.pending_delete.as_ref() == Some(&id) {
                    self.library.pending_delete = None;
                }
                self.delete_saved(id, cx);
            }
            GalleryEvent::Rename { id, title } => {
                self.change_library(false, move |store| store.rename(&id, &title), cx)
            }
            GalleryEvent::SetScope { id, shared } => {
                self.change_library(false, move |store| store.set_shared(&id, shared), cx)
            }
            GalleryEvent::OpenFullScreen { id } => self.open_saved_board(&id, win, cx),
            GalleryEvent::OpenSourceChat { id } => {
                self.board_chat(&id, Target::BoardChat, None, win, cx)
            }
            GalleryEvent::OpenInCurrentChat { id } => {
                self.board_chat(&id, Target::CurrentChat, None, win, cx)
            }
            GalleryEvent::OpenInNewChat { id } => {
                self.board_chat(&id, Target::NewChat, None, win, cx)
            }
            GalleryEvent::RefreshData { id } => {
                self.open_saved_board(&id, win, cx);
                if let Some(solo) = &self.library.standalone {
                    solo.update(cx, |v, cx| v.open_refresh_confirm(cx));
                }
            }
        }
    }

    pub(crate) fn open_saved_board(&mut self, id: &str, win: &mut Window, cx: &mut Context<Self>) {
        let filtered = self
            .library
            .gallery
            .as_ref()
            .and_then(|v| v.read(cx).standalone_context(id));
        let (neighbors, index) = match filtered {
            Some(data) => data,
            None => {
                let all = self.saved_board_summaries(cx);
                let Some(i) = all.iter().position(|s| s.id == id) else {
                    self.notify(Notification::error(tr("The board is unavailable")), cx);
                    return;
                };
                (all, i)
            }
        };
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let handoff = self
            .library
            .gallery
            .as_ref()
            .map(|v| v.read(cx).standalone_handoff(id, dark))
            .unwrap_or_default();
        if !self.library.open() {
            self.uncover(win, cx);
        }
        self.close_board(cx);
        self.leave_standalone();
        let loader = Library::loader(cx);
        let view = cx.new(|cx| {
            StandaloneBoard::new(neighbors, index, loader, win, cx).with_opening(handoff, dark)
        });
        self.library.solo_sub = Some(cx.subscribe_in(&view, win, Self::solo_event));
        self.library.standalone = Some(view);
        self.sync_covered(cx);
        self.mount_standalone(id, win, cx);
        cx.notify();
    }

    fn leave_standalone(&mut self) {
        self.library.epoch += 1;
        self.library.page = None;
        self.library.pending_board = None;
        self.library.bounds = None;
        self.library.solo_sub = None;
        self.library.standalone = None;
        self.library.closing_sub = None;
        self.library.closing_standalone = None;
    }

    fn solo_event(
        &mut self,
        view: &Entity<StandaloneBoard>,
        event: &StandaloneEvent,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library.standalone.as_ref() != Some(view) {
            return;
        }
        match event {
            StandaloneEvent::Back { last_id } => {
                if let Some(gallery) = self.library.gallery.clone() {
                    self.library.epoch += 1;
                    self.library.page = None;
                    self.library.pending_board = None;
                    self.library.bounds = None;
                    self.library.solo_sub = None;
                    let leaving = self.library.standalone.take();
                    gallery.update(cx, |g, cx| g.focus_board(last_id, win, cx));
                    let target = gallery.read(cx).card_target_lookup(last_id);
                    if let Some(leaving) = leaving
                        && leaving.update(cx, |v, cx| v.begin_closing(target, cx))
                    {
                        self.library.closing_sub = Some(cx.subscribe(
                            &leaving,
                            |ws, view, ev: &StandaloneEvent, cx| {
                                if matches!(ev, StandaloneEvent::CloseFinished)
                                    && ws.library.closing_standalone.as_ref() == Some(&view)
                                {
                                    ws.library.closing_sub = None;
                                    ws.library.closing_standalone = None;
                                    cx.notify();
                                }
                            },
                        ));
                        self.library.closing_standalone = Some(leaving);
                    }
                    cx.notify();
                } else {
                    self.close_library(win, cx);
                }
            }
            StandaloneEvent::MarkOpened { id } => Library::mark(id.clone(), cx),
            StandaloneEvent::Navigated { id, .. } => {
                if let Some(gallery) = self.library.gallery.as_ref() {
                    let dark = Theme::get(cx).appearance == Appearance::Dark;
                    let (snapshot, high_res) = gallery.read(cx).cached_snapshot(id, dark);
                    view.update(cx, |v, cx| v.prime_snapshot(snapshot, high_res, dark, cx));
                }
                self.mount_standalone(id, win, cx);
            }
            StandaloneEvent::PageBoundsChanged(bounds) => {
                self.library.bounds = Some(*bounds);
                self.try_open_pending_standalone(win, cx);
                self.sync_standalone(win, cx);
            }
            StandaloneEvent::RefreshData { id, target, .. } => {
                self.board_chat(id, *target, Some(String::new()), win, cx)
            }
            StandaloneEvent::AskAgent { id, target, prompt } => {
                self.board_chat(id, *target, prompt.clone(), win, cx)
            }
            StandaloneEvent::Network(action) => self.handle_network_action(action.clone(), cx),
            StandaloneEvent::CloseFinished => {}
        }
    }
}
