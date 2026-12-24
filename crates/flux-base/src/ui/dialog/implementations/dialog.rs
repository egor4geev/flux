use std::future::Future;

use gpui::{App, AsyncWindowContext, PromptButton, PromptLevel, SharedString, Window};

use crate::api::ButtonRole;
use crate::icons::IconName;
use crate::ui::dialog::{Dialog, DialogButton, DialogFile, DialogPoint, ask, ask_async};

impl Dialog {
    pub fn new(level: PromptLevel, title: impl Into<SharedString>) -> Self {
        Self {
            level,
            icon: None,
            title: title.into(),
            message: None,
            details: None,
            folded: false,
            files: Vec::new(),
            points: Vec::new(),
            buttons: Vec::new(),
            dont_ask_again: false,
        }
    }

    pub fn info(title: impl Into<SharedString>) -> Self {
        Self::new(PromptLevel::Info, title)
    }

    pub fn warning(title: impl Into<SharedString>) -> Self {
        Self::new(PromptLevel::Warning, title)
    }

    #[allow(dead_code)] // Kept with info and warning: every level has a constructor.
    pub fn critical(title: impl Into<SharedString>) -> Self {
        Self::new(PromptLevel::Critical, title)
    }

    /// What the question is about, instead of the sign of its level.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// [`Self::details`] behind a "Details" line: what a program said, for those who want to read it.
    pub fn folded_details(self, details: impl Into<SharedString>) -> Self {
        Self {
            folded: true,
            ..self.details(details)
        }
    }

    /// The files the question is about ([`DialogFile`]).
    pub fn files(mut self, files: impl IntoIterator<Item = DialogFile>) -> Self {
        self.files.extend(files);
        self
    }

    /// A line with an icon under the message; `warning` — in the warning tone.
    pub fn point(mut self, icon: IconName, text: impl Into<SharedString>, warning: bool) -> Self {
        self.points.push(DialogPoint {
            icon,
            text: text.into(),
            warning,
        });
        self
    }

    pub fn button(mut self, label: impl Into<SharedString>, role: ButtonRole) -> Self {
        self.buttons.push(DialogButton {
            label: label.into(),
            role,
        });
        self
    }

    pub fn primary(self, label: impl Into<SharedString>) -> Self {
        self.button(label, ButtonRole::Primary)
    }

    pub fn normal(self, label: impl Into<SharedString>) -> Self {
        self.button(label, ButtonRole::Normal)
    }

    pub fn danger(self, label: impl Into<SharedString>) -> Self {
        self.button(label, ButtonRole::Danger)
    }

    pub fn cancel(self, label: impl Into<SharedString>) -> Self {
        self.button(label, ButtonRole::Cancel)
    }

    pub fn dont_ask_again(mut self) -> Self {
        self.dont_ask_again = true;
        self
    }

    /// [`ask`], for the button only: `Some(index)`, `None` — dismissed.
    pub fn show(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Future<Output = Option<usize>> + use<> {
        let answer = ask(self, window, cx);
        async move { answer.await.map(|answer| answer.button) }
    }

    /// [`Dialog::show`] from an async task of the window.
    pub async fn show_async(self, cx: &mut AsyncWindowContext) -> Option<usize> {
        ask_async(self, cx).await.map(|answer| answer.button)
    }

    /// A dialog from a plain `window.prompt`: Cancel buttons back out, the first other button is
    /// the main one.
    pub(in crate::ui::dialog) fn from_prompt(
        level: PromptLevel,
        message: &str,
        detail: Option<&str>,
        buttons: &[PromptButton],
    ) -> Self {
        let mut dialog = Dialog::new(level, message.to_string());
        dialog.message = detail.map(|detail| detail.to_string().into());
        let mut primary = false;
        for button in buttons {
            let role = if matches!(button, PromptButton::Cancel(_)) {
                ButtonRole::Cancel
            } else if !primary {
                primary = true;
                ButtonRole::Primary
            } else {
                ButtonRole::Normal
            };
            dialog = dialog.button(button.label().clone(), role);
        }
        dialog
    }

    fn has(&self, role: ButtonRole) -> bool {
        self.buttons.iter().any(|button| button.role == role)
    }

    /// Button indices left to right: the destructive alternatives on the left (when there is a main
    /// button), then Cancel, the rest, and the main button on the right.
    pub(in crate::ui::dialog) fn display_order(&self) -> (Vec<usize>, Vec<usize>) {
        let alternatives = self.has(ButtonRole::Primary);
        let indices = |role: ButtonRole| {
            self.buttons
                .iter()
                .enumerate()
                .filter(move |(_, button)| button.role == role)
                .map(|(index, _)| index)
        };
        let left: Vec<usize> = if alternatives {
            indices(ButtonRole::Danger).collect()
        } else {
            Vec::new()
        };
        let mut right: Vec<usize> = indices(ButtonRole::Cancel)
            .chain(indices(ButtonRole::Normal))
            .collect();
        if !alternatives {
            right.extend(indices(ButtonRole::Danger));
        }
        right.extend(indices(ButtonRole::Primary));
        (left, right)
    }

    /// The destructive button of a dialog that has no main one ("Delete"): it is the dialog's action.
    pub(in crate::ui::dialog) fn main_danger(&self) -> Option<usize> {
        if self.has(ButtonRole::Primary) {
            return None;
        }
        self.buttons
            .iter()
            .rposition(|button| button.role == ButtonRole::Danger)
    }

    /// The button focused first: the main one, else Cancel, else the rightmost.
    pub(in crate::ui::dialog) fn default_button(&self) -> Option<usize> {
        let position = |role| self.buttons.iter().position(|b| b.role == role);
        position(ButtonRole::Primary)
            .or_else(|| position(ButtonRole::Cancel))
            .or_else(|| self.display_order().1.last().copied())
            .or_else(|| self.display_order().0.first().copied())
    }

    /// Esc: Cancel; a dialog with a single button (a message) closes with it.
    pub(in crate::ui::dialog) fn cancel_button(&self) -> Option<usize> {
        self.buttons
            .iter()
            .position(|button| button.role == ButtonRole::Cancel)
            .or_else(|| (self.buttons.len() == 1).then_some(0))
    }

    /// ⌘D: the only destructive button of a dialog that has a main one ("Don't Save").
    pub(in crate::ui::dialog) fn danger_button(&self) -> Option<usize> {
        if !self.has(ButtonRole::Primary) {
            return None;
        }
        let mut danger = self
            .buttons
            .iter()
            .enumerate()
            .filter(|(_, button)| button.role == ButtonRole::Danger)
            .map(|(index, _)| index);
        match (danger.next(), danger.next()) {
            (Some(index), None) => Some(index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_closes_with_esc() {
        let message = Dialog::info("Done").primary("OK");
        assert_eq!(message.cancel_button(), Some(0));
        let two = Dialog::info("?").primary("Apply").normal("Later");
        assert_eq!(two.cancel_button(), None);
    }
}
