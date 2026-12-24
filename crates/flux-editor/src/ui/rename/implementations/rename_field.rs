use flux_lsp::lsp_types::request::{References, Rename};
use flux_lsp::lsp_types::{ReferenceContext, ReferenceParams, RenameParams};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, Render, SharedString, Window,
};

use crate::locations::from_locations;
use crate::model::rename::places_note;
use crate::navigation::{Request, error_message, supported};
use crate::ui::popup::form;
use crate::ui::rename::structs::rename_field::ApplyRenameFn;
use crate::ui::rename::{Confirm, Dismiss, Places, RenameField, State};
use flux_base::i18n::tr;
use flux_base::input::{InputEvent, TextInput};
use flux_base::theme::Theme;

impl EventEmitter<DismissEvent> for RenameField {}

impl RenameField {
    pub fn new(
        request: Request,
        name: String,
        on_apply: ApplyRenameFn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(tr("New name"), cx).code().borderless();
            input.set_text(&name, cx);
            input.select_all(cx);
            input
        });
        // Typing clears the error of the previous attempt.
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => {
                if matches!(this.state, State::Failed(_)) {
                    this.state = State::Editing;
                    cx.notify();
                }
            }
        });
        let places = look_for_places(&request, cx);
        Self {
            places,
            position: request.position_params(),
            server: request.server,
            old_name: name,
            input,
            on_apply,
            state: State::Editing,
            _subscription: subscription,
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Renaming { .. }) {
            return;
        }
        let new_name = self.input.read(cx).text().trim().to_string();
        if new_name.is_empty() {
            self.state = State::Failed(tr("Type a new name").into());
            return cx.notify();
        }
        if new_name == self.old_name {
            return cx.emit(DismissEvent);
        }
        let response = self.server.request::<Rename>(RenameParams {
            text_document_position: self.position.clone(),
            new_name,
            work_done_progress_params: Default::default(),
        });
        let server = self.server.clone();
        let on_apply = self.on_apply.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let failure: SharedString = match response.await {
                Ok(Some(edit)) => {
                    let applied =
                        cx.update(|window, cx| on_apply(&edit, server.clone(), window, cx));
                    match applied {
                        Ok(Ok(())) => {
                            this.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
                            return;
                        }
                        Ok(Err(error)) => error.into(),
                        Err(_) => return,
                    }
                }
                Ok(None) => tr("Nothing to rename here").into(),
                Err(error) => match error_message("{0}", &error, &server) {
                    Some(message) => message.into(),
                    None => return,
                },
            };
            this.update(cx, |this, cx| {
                this.state = State::Failed(failure);
                cx.notify();
            })
            .ok();
        });
        self.state = State::Renaming { _task: task };
        cx.notify();
    }
}

impl Focusable for RenameField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for RenameField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = match (&self.state, &self.places) {
            (State::Failed(error), _) => Err(error.clone()),
            (State::Renaming { .. }, _) => Ok(tr("Renaming…").into()),
            (State::Editing, Places::Looking { .. }) => Ok(tr("Looking for places…").into()),
            (State::Editing, Places::Found(note)) => Ok(note.clone()),
            (State::Editing, Places::Failed(error)) => Err(error.clone()),
        };
        form(&self.input, note, Theme::ui(cx))
            .key_context("RenameField")
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
    }
}

/// Asks where the symbol is used: the note says how much the new name changes.
fn look_for_places(request: &Request, cx: &mut Context<RenameField>) -> Places {
    let finds = request
        .server
        .capabilities()
        .is_some_and(|capabilities| supported(&capabilities.references_provider));
    if !finds {
        return Places::Found(tr("Type a new name").into());
    }
    let server = request.server.clone();
    let response = server.request::<References>(ReferenceParams {
        text_document_position: request.position_params(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: ReferenceContext {
            include_declaration: true,
        },
    });
    let task = cx.spawn(async move |this, cx| {
        let places = match response.await {
            Ok(locations) => {
                let targets = from_locations(locations.unwrap_or_default());
                Places::Found(places_note(&targets).into())
            }
            Err(error) => match error_message("{0}", &error, &server) {
                Some(message) => Places::Failed(message.into()),
                None => Places::Found(tr("Type a new name").into()),
            },
        };
        this.update(cx, |this, cx| {
            this.places = places;
            cx.notify();
        })
        .ok();
    });
    Places::Looking { _task: task }
}
