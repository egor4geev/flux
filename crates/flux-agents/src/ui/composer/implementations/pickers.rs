//! The menus under the field: what to attach, the agent, the model and its effort, the permission
//! mode.

use flux_agent::{ModeOption, ModeRole};
use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, SharedString, Window};

use crate::model::composer::{
    Choice, effort_short, find_model, menu_modes, mode_detail, mode_role, mode_role_label,
    next_mode, option_name, reported_model_name,
};
use crate::ui::composer::{
    ChooseAgent, Composer, CycleMode, MenuEntry, MenuPick, OpenMenu, Picker, PickerMenu,
};
use flux_agent::ModelOption;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::motion;
use flux_base::settings;
use flux_base::theme::{Theme, UiColors};
use gpui::App;

/// A menu stays this far under the window's top.
const TOP_MARGIN: f32 = 48.;
/// A menu is never lower than this, however low the window.
const MIN_HEIGHT: f32 = 160.;

/// The icon of a mode, and its color in the menu and under the field.
pub(in crate::ui::composer) fn mode_icon(role: ModeRole, ui: UiColors) -> (IconName, gpui::Hsla) {
    let name = match role {
        ModeRole::Default | ModeRole::Custom => IconName::Shield,
        ModeRole::AcceptEdits => IconName::Check,
        ModeRole::Plan => IconName::Plan,
        ModeRole::DontAsk => IconName::Lock,
        ModeRole::Auto => IconName::Bolt,
        ModeRole::BypassPermissions => IconName::Warning,
    };
    let color = match role {
        ModeRole::BypassPermissions => ui.error,
        _ => ui.text_soft,
    };
    (name, color)
}

impl Composer {
    // --- What the session runs with ---

    /// The model entry the session runs with: the one just picked here; the one the CLI reports
    /// (by the id the alias resolves to, otherwise by name); before the first turn, the settings'
    /// default or "default".
    pub(in crate::ui::composer) fn current_model<'a>(
        &self,
        models: &'a [ModelOption],
        cx: &App,
    ) -> Option<&'a ModelOption> {
        let session = self.session.read(cx);
        let reported = session.model().info.model.clone();
        if let Some(choice) = &self.model_choice
            && choice.reported == reported
            && let Some(value) = &choice.value
        {
            return models.iter().find(|model| &model.id == value);
        }
        let preferred = settings::agent_config(session.agent_id().as_str(), cx)
            .model
            .or_else(|| session.default_model().map(str::to_string));
        find_model(models, reported.as_deref(), preferred.as_deref())
    }

    /// The model as the row under the field names it.
    pub(in crate::ui::composer) fn model_name(&self, models: &[ModelOption], cx: &App) -> String {
        let reported = self.session.read(cx).model().info.model.clone();
        let picked = self
            .model_choice
            .as_ref()
            .is_some_and(|choice| choice.reported == reported);
        if !picked && let Some(id) = &reported {
            return reported_model_name(models, id).to_string();
        }
        match self.current_model(models, cx) {
            Some(model) => option_name(model),
            None => tr("Model").to_string(),
        }
    }

    pub(in crate::ui::composer) fn shown_effort(&self, cx: &App) -> Option<String> {
        Choice::shown(
            &self.effort_choice,
            &self.session.read(cx).model().info.effort,
        )
    }

    pub(in crate::ui::composer) fn shown_mode(&self, cx: &App) -> String {
        Choice::shown(&self.mode_choice, &self.session.read(cx).model().info.mode)
    }

    /// The session's model has Auto mode (unknown before the CLI lists its models: no).
    fn auto_mode(&self, cx: &App) -> bool {
        let models = &self.session.read(cx).model().models;
        self.current_model(models, cx)
            .is_some_and(|model| model.supports_auto_mode)
    }

    fn choose_model(&mut self, model: String, cx: &mut Context<Self>) {
        let value = Some(model);
        let reported = self.session.read(cx).model().info.model.clone();
        self.model_choice = Some(Choice {
            value: value.clone(),
            reported,
        });
        self.session
            .update(cx, |session, cx| session.set_model(value, cx));
    }

    fn choose_effort(&mut self, effort: String, cx: &mut Context<Self>) {
        let reported = self.session.read(cx).model().info.effort.clone();
        self.effort_choice = Some(Choice {
            value: Some(effort.clone()),
            reported,
        });
        self.session
            .update(cx, |session, cx| session.set_effort(Some(effort), cx));
    }

    fn choose_mode(&mut self, mode: String, cx: &mut Context<Self>) {
        let reported = self.session.read(cx).model().info.mode.clone();
        self.mode_choice = Some(Choice {
            value: mode.clone(),
            reported,
        });
        self.session
            .update(cx, |session, cx| session.set_mode(mode, cx));
        cx.notify();
    }

    pub(in crate::ui::composer) fn cycle_mode(
        &mut self,
        _: &CycleMode,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let available = self.session.read(cx).model().info.available_modes.clone();
        if let Some(mode) = next_mode(&available, &self.shown_mode(cx), self.auto_mode(cx)) {
            self.choose_mode(mode, cx);
        }
    }

    // --- The menus ---

    /// A click on a picker: its menu, or, over it, the menu closes.
    pub(in crate::ui::composer) fn toggle_menu(
        &mut self,
        picker: Picker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The press outside the menu has closed it already.
        if self.menu_pressed.take() == Some(picker) {
            if let Some(open) = self.menu.take() {
                self.let_go(open);
            }
            self.focus(window, cx);
            return cx.notify();
        }
        let menu = match picker {
            Picker::Attach => self.attach_menu(cx),
            Picker::Agent => self.agent_menu(cx),
            Picker::Model => self.model_menu(cx),
            Picker::Mode => self.mode_menu(cx),
        };
        self.show_menu(picker, menu, window, cx);
    }

    fn show_menu(
        &mut self,
        picker: Picker,
        menu: Entity<PickerMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(anchor) = self.picker_bounds.get(&picker).copied() else {
            return;
        };
        if let Some(open) = self.menu.take() {
            self.let_go(open);
        }
        let room = (f32::from(anchor.top()) - TOP_MARGIN).max(MIN_HEIGHT);
        menu.update(cx, |menu, _| menu.max_height = room);
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.subscribe_in(&menu, window, |this, menu, pick: &MenuPick, window, cx| {
                this.close_menu(menu, window, cx);
                this.take_pick(pick.clone(), window, cx);
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(OpenMenu {
            picker,
            menu,
            anchor,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_menu(
        &mut self,
        menu: &Entity<PickerMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        if let Some(open) = self.menu.take() {
            self.let_go(open);
        }
        if had_focus {
            self.focus(window, cx);
        }
        cx.notify();
    }

    /// A closed menu fades out toward its button, taking no input; its subscriptions go at once.
    fn let_go(&mut self, open: OpenMenu) {
        let corner = open.corner();
        self.menu_leaving = motion::enabled().then(|| motion::Leaving::new((open.menu, corner)));
    }

    fn take_pick(&mut self, pick: MenuPick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            MenuPick::Files => self.choose_files(window, cx),
            MenuPick::EditorSelection => self.add_selection(window, cx),
            MenuPick::ProjectFile => self.type_mention(window, cx),
            MenuPick::Agent(agent) => {
                let agent_id = agent.into();
                window.dispatch_action(Box::new(ChooseAgent { agent_id }), cx)
            }
            MenuPick::Model(model) => self.choose_model(model, cx),
            MenuPick::Effort(effort) => self.choose_effort(effort, cx),
            MenuPick::AgentSettings => window.dispatch_action(Box::new(crate::OpenSettings), cx),
            MenuPick::Mode(mode) => {
                let available = &self.session.read(cx).model().info.available_modes;
                let bypass = mode_role(available, &mode) == ModeRole::BypassPermissions;
                if bypass && self.shown_mode(cx) != mode {
                    let menu = self.bypass_menu(mode, cx);
                    self.show_menu(Picker::Mode, menu, window, cx);
                } else {
                    self.choose_mode(mode, cx)
                }
            }
            MenuPick::TurnOn(mode) => self.choose_mode(mode, cx),
            MenuPick::Nothing => {}
        }
        cx.notify();
    }

    fn agent_menu(&self, cx: &mut Context<Self>) -> Entity<PickerMenu> {
        let ui = Theme::ui(cx);
        let current = self.session.read(cx).agent_id().clone();
        let factories = crate::connected_factories(cx);
        cx.new(|cx| {
            let menu = PickerMenu::new(220., cx).title(tr("Agent"));
            factories.iter().fold(menu, |menu, factory| {
                let agent = factory.descriptor();
                let pick = MenuPick::Agent(agent.id.as_str().to_string());
                menu.entry(
                    MenuEntry::new(pick, agent.name.clone())
                        .glyph(
                            flux_base::icons::agent_icon_name(&agent.icon),
                            flux_base::icons::agent_brand_color(agent, ui),
                        )
                        .checked(agent.id == current),
                )
            })
        })
    }

    /// The model and the effort, as the agent lists them, and the way to its settings.
    fn model_menu(&self, cx: &mut Context<Self>) -> Entity<PickerMenu> {
        let ui = Theme::ui(cx);
        let session = self.session.read(cx);
        let agent = session.descriptor().name.clone();
        let models = session.model().models.clone();
        let current = self.current_model(&models, cx);
        let current_id = current.map(|model| model.id.clone());
        let efforts = current.map_or_else(Vec::new, |model| model.efforts.clone());
        let effort = self.shown_effort(cx);
        cx.new(|cx| {
            let mut menu = PickerMenu::new(264., cx);
            if !models.is_empty() {
                menu = menu.heading(trf("Model · listed by {0}", &[&agent]));
            }
            for model in &models {
                let note = (model.id == "default").then(|| tr("by default"));
                menu = menu.entry(
                    MenuEntry::new(MenuPick::Model(model.id.clone()), option_name(model))
                        .note(note)
                        .enabled(!model.disabled)
                        .checked(current_id.as_ref() == Some(&model.id)),
                );
            }
            if !efforts.is_empty() {
                menu = menu.separator().heading(tr("Effort"));
            }
            for option in &efforts {
                menu = menu.entry(
                    MenuEntry::new(
                        MenuPick::Effort(option.id.clone()),
                        effort_short(&option.id, &efforts),
                    )
                    .checked(effort.as_ref() == Some(&option.id)),
                );
            }
            if !models.is_empty() {
                menu = menu.separator();
            }
            menu.entry(
                MenuEntry::new(MenuPick::AgentSettings, trf("{0} Settings…", &[&agent]))
                    .glyph(IconName::Settings, ui.text_muted),
            )
        })
    }

    fn mode_menu(&self, cx: &mut Context<Self>) -> Entity<PickerMenu> {
        let ui = Theme::ui(cx);
        let session = self.session.read(cx);
        let agent = session.descriptor().name.clone();
        let available = session.model().info.available_modes.clone();
        let current = self.shown_mode(cx);
        let modes: Vec<ModeOption> = menu_modes(&available, &current, self.auto_mode(cx))
            .into_iter()
            .cloned()
            .collect();
        cx.new(|cx| {
            let title = trf("Permissions · {0}", &[&agent]);
            let menu = PickerMenu::new(304., cx).title(title);
            modes
                .into_iter()
                .fold(menu, |menu, mode| {
                    let (glyph, color) = mode_icon(mode.role, ui);
                    let bypass = mode.role == ModeRole::BypassPermissions;
                    // It stands apart: nothing is checked in it.
                    let menu = if bypass { menu.separator() } else { menu };
                    menu.entry(
                        MenuEntry::new(
                            MenuPick::Mode(mode.id.clone()),
                            mode_role_label(mode.role, &mode.name),
                        )
                        .glyph(glyph, color)
                        .detail(mode_detail(&mode))
                        .danger(bypass)
                        .checked(current == mode.id),
                    )
                })
                .separator()
                .note(tr("The mode applies to this chat only."))
        })
    }

    /// Bypass permissions takes a second, explicit answer.
    fn bypass_menu(&self, mode: String, cx: &mut Context<Self>) -> Entity<PickerMenu> {
        let ui = Theme::ui(cx);
        let agent = self.session.read(cx).descriptor().name.clone();
        let label = mode_role_label(ModeRole::BypassPermissions, "");
        cx.new(|cx| {
            PickerMenu::new(304., cx)
                .title(trf("Turn on “{0}”?", &[&label]))
                .note(trf(
                    "{0} will edit files and run commands without asking.",
                    &[&agent],
                ))
                .separator()
                .entry(
                    MenuEntry::new(MenuPick::TurnOn(mode), tr("Turn on"))
                        .glyph(IconName::Warning, ui.error)
                        .danger(true),
                )
                .entry(
                    MenuEntry::new(MenuPick::Nothing, tr("Don't turn on"))
                        .glyph(IconName::Close, ui.text_muted),
                )
        })
    }

    // --- What goes along with the message ---

    fn attach_menu(&self, cx: &mut Context<Self>) -> Entity<PickerMenu> {
        let ui = Theme::ui(cx);
        let keys = flux_base::components::shortcut_for(&crate::AddSelectionToClaude, cx);
        let selection: SharedString = match &self.editor_context {
            Some(context) => context.label().into(),
            None => tr("Editor selection").into(),
        };
        // A chip in sight goes along already.
        let shown = self.shown_context().is_some();
        cx.new(|cx| {
            PickerMenu::new(312., cx)
                .heading(tr("Add to the message"))
                .entry(
                    MenuEntry::new(MenuPick::Files, tr("Attach pictures or files…"))
                        .glyph(IconName::Paperclip, ui.text_muted),
                )
                .entry(
                    MenuEntry::new(MenuPick::EditorSelection, selection)
                        .glyph(IconName::Hash, ui.text_muted)
                        .keys(keys)
                        .checked(shown)
                        .enabled(!shown),
                )
                .entry(
                    MenuEntry::new(MenuPick::ProjectFile, tr("A file of the project…"))
                        .glyph(IconName::At, ui.text_muted)
                        .keys(Some("@".into())),
                )
                .separator()
                .note(tr(
                    "PNG, JPEG, GIF, WebP up to 10 MB; other files go as mentions.",
                ))
        })
    }

    /// The attach button: pictures to attach, other files to mention.
    fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(tr("Attach").into()),
        });
        let this = cx.entity().downgrade();
        window
            .spawn(cx, async move |cx| {
                let Ok(Ok(Some(paths))) = paths.await else {
                    return;
                };
                this.update_in(cx, |this, window, cx| this.add_paths(paths, window, cx))
                    .ok();
            })
            .detach();
    }

    /// The editor's file and lines: the chip comes back; without one (sharing the selection is
    /// off) the window adds a mention, as ⌥⌘K does.
    fn add_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor_context.is_some() {
            self.context_hidden = false;
        } else {
            window.dispatch_action(Box::new(crate::AddSelectionToClaude), cx);
        }
    }

    /// `@` at the caret: the list of the project's files opens over the field.
    fn type_mention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed = None;
        let before = self.input.read(cx);
        let caret = before.cursor();
        let glued = caret > 0
            && before
                .text()
                .chars()
                .nth(caret - 1)
                .is_some_and(|ch| !ch.is_whitespace());
        let mention = if glued { " @" } else { "@" };
        self.type_text(mention, window, cx);
    }

    /// The menu over its button, and the one that closed, fading out.
    pub(in crate::ui::composer) fn render_menus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        use crate::ui::composer::place_menu;
        let menu = self.menu.as_ref().map(|open| {
            let corner = open.corner();
            let view = motion::Appear::pop((0., 1.)).apply_from(
                ("claude-composer-menu", open.menu.entity_id().as_u64()),
                corner,
                gpui::div().child(open.menu.clone()),
            );
            place_menu(corner, view)
        });
        if self
            .menu_leaving
            .take_if(|leaving| leaving.done())
            .is_some()
        {
            let this = cx.weak_entity();
            cx.defer(move |cx| {
                this.update(cx, |_, cx| cx.notify()).ok();
            });
        }
        let leaving = self.menu_leaving.as_ref().map(|leaving| {
            let (menu, corner) = leaving.value.clone();
            let view = gpui::div().child(menu);
            let view = motion::leaving_from(view, leaving.progress(window), corner);
            place_menu(corner, motion::inert(view))
        });
        leaving.into_iter().chain(menu).collect()
    }
}
