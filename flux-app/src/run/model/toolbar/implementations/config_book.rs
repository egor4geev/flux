use std::collections::HashMap;

use flux_run::{ConfigSource, RunConfig};

use crate::run::model::toolbar::{
    ConfigBook, ConfigFault, ConfigForm, ConfigWrite, ConfigsWritten, EditingTarget,
    EditorSnapshot, PROJECT_ROOT,
};

impl ConfigBook {
    /// The configurations of the project with `edited` in the form, or the first there is. `blank` —
    /// a new one, for a project without any.
    ///
    /// What a mark in the code runs is in no list: the form starts with the one saved of it before,
    /// else with a new one made of it.
    pub(crate) fn new(
        snapshot: EditorSnapshot,
        edited: Option<RunConfig>,
        blank: impl FnOnce() -> RunConfig,
    ) -> Self {
        let mut book = Self {
            baseline_raw: snapshot.baseline_raw,
            saved: snapshot.saved_project,
            auto: snapshot.auto_configs,
            new: Vec::new(),
            edits: HashMap::new(),
            current: EditingTarget::NewDraft(0),
        };
        let found = match &edited {
            Some(edited) => book.find(edited),
            None if !book.saved.is_empty() => Some(EditingTarget::SavedProject(0)),
            None if !book.auto.is_empty() => Some(EditingTarget::AutoCopy(0)),
            None => None,
        };
        match found {
            Some(target) => book.current = target,
            None => book.new.push(edited.unwrap_or_else(blank)),
        }
        book
    }

    fn find(&self, edited: &RunConfig) -> Option<EditingTarget> {
        let saved_as = |same: fn(&RunConfig, &RunConfig) -> bool| {
            let index = self.saved.iter().position(|config| same(config, edited))?;
            Some(EditingTarget::SavedProject(index))
        };
        let auto = || {
            let index = self.auto.iter().position(|config| config.id == edited.id)?;
            Some(EditingTarget::AutoCopy(index))
        };
        // `main` and `tests` are in many files: what isn't in the project's file is told by what it
        // runs as well.
        let same_name = |config: &RunConfig, edited: &RunConfig| {
            let named =
                edited.source == ConfigSource::Project || added_to(config, edited) == Some(0);
            config.name == edited.name && named
        };
        saved_as(|config, edited| config.id == edited.id && config.name == edited.name)
            .or_else(auto)
            .or_else(|| saved_as(same_name))
            .or_else(|| {
                saved_as(|config, edited| {
                    config.name == edited.name && added_to(config, edited).is_some()
                })
            })
            .or_else(|| saved_as(|config, edited| config.id == edited.id))
    }

    pub(crate) fn current(&self) -> EditingTarget {
        self.current
    }

    pub(crate) fn select(&mut self, target: EditingTarget) {
        if self.original(target).is_some() {
            self.current = target;
        }
    }

    pub(crate) fn saved(&self) -> impl Iterator<Item = (EditingTarget, &RunConfig)> {
        let saved = self.saved.iter().enumerate();
        saved.map(|(index, config)| (EditingTarget::SavedProject(index), config))
    }

    pub(crate) fn found(&self) -> impl Iterator<Item = (EditingTarget, &RunConfig)> {
        let auto = self.auto.iter().enumerate();
        auto.map(|(index, config)| (EditingTarget::AutoCopy(index), config))
    }

    pub(crate) fn drafts(&self) -> impl Iterator<Item = (EditingTarget, &RunConfig)> {
        let new = self.new.iter().enumerate();
        new.map(|(index, config)| (EditingTarget::NewDraft(index), config))
    }

    /// The configuration as it was when the window opened.
    fn original(&self, target: EditingTarget) -> Option<&RunConfig> {
        match target {
            EditingTarget::SavedProject(index) => self.saved.get(index),
            EditingTarget::AutoCopy(index) => self.auto.get(index),
            EditingTarget::NewDraft(index) => self.new.get(index),
        }
    }

    /// What the form shows for the one in it.
    pub(crate) fn form(&self) -> Option<ConfigForm> {
        self.form_of(self.current)
    }

    fn form_of(&self, target: EditingTarget) -> Option<ConfigForm> {
        let edited = self.edits.get(&target).cloned();
        edited.or_else(|| self.original(target).map(ConfigForm::of))
    }

    /// The configuration the form makes, for the preview and its icon.
    pub(crate) fn preview(&self) -> Option<RunConfig> {
        Some(self.form()?.to_config(self.original(self.current)?))
    }

    /// The name in the list: the one in the form, unless it is empty.
    pub(crate) fn name(&self, target: EditingTarget) -> &str {
        let edited = self.edits.get(&target).map(|form| form.name.trim());
        let original = self.original(target).map(|config| config.name.as_str());
        edited
            .filter(|name| !name.is_empty())
            .or(original)
            .unwrap_or_default()
    }

    /// Takes what the fields say of the one in the form; whether it is news.
    pub(crate) fn keep(&mut self, form: ConfigForm) -> bool {
        let Some(original) = self.original(self.current).map(ConfigForm::of) else {
            return false;
        };
        let before = self.edits.get(&self.current).unwrap_or(&original);
        let news = !form.is_same(before);
        match form.is_same(&original) {
            true => self.edits.remove(&self.current),
            false => self.edits.insert(self.current, form),
        };
        news
    }

    /// It has changes to save.
    pub(crate) fn is_changed(&self, target: EditingTarget) -> bool {
        self.edits.contains_key(&target)
    }

    pub(crate) fn has_changes(&self) -> bool {
        !self.edits.is_empty()
    }

    /// What Save writes, in the order of the file: the changed ones, and what came from a mark in the
    /// code — the window was opened to keep it, whichever is in the form now.
    fn unsaved(&self) -> Vec<EditingTarget> {
        let from_mark = |target, config: &RunConfig| {
            matches!(target, EditingTarget::NewDraft(_)) && !config.command.trim().is_empty()
        };
        let all = self.saved().chain(self.drafts()).chain(self.found());
        all.filter(|(target, config)| self.is_changed(*target) || from_mark(*target, config))
            .map(|(target, _)| target)
            .collect()
    }

    pub(crate) fn unsaved_names(&self) -> Vec<&str> {
        let unsaved = self.unsaved().into_iter();
        unsaved.map(|target| self.name(target)).collect()
    }

    /// A new configuration in the form: `blank`, or the untouched one there is already.
    pub(crate) fn start_draft(&mut self, blank: RunConfig) {
        let untouched = |index: &usize| {
            let target = EditingTarget::NewDraft(*index);
            !self.is_changed(target) && self.new[*index].command.trim().is_empty()
        };
        let index = (0..self.new.len()).find(untouched).unwrap_or_else(|| {
            self.new.push(blank);
            self.new.len() - 1
        });
        self.current = EditingTarget::NewDraft(index);
    }

    /// A new configuration goes, unsaved; the first there is comes into the form.
    pub(crate) fn drop_draft(&mut self, index: usize, blank: impl FnOnce() -> RunConfig) {
        if index >= self.new.len() {
            return;
        }
        self.new.remove(index);
        self.forget(EditingTarget::NewDraft(index));
        self.select_first(blank);
    }

    /// Without the changes of `gone`; the ones after it in its list have moved up.
    fn forget(&mut self, gone: EditingTarget) {
        use EditingTarget::*;
        let edits = std::mem::take(&mut self.edits).into_iter();
        let moved = edits.filter(|(target, _)| *target != gone);
        let moved = moved.map(|(target, form)| {
            let target = match (target, gone) {
                (SavedProject(index), SavedProject(gone)) if index > gone => {
                    SavedProject(index - 1)
                }
                (NewDraft(index), NewDraft(gone)) if index > gone => NewDraft(index - 1),
                _ => target,
            };
            (target, form)
        });
        self.edits = moved.collect();
    }

    fn select_first(&mut self, blank: impl FnOnce() -> RunConfig) {
        let all = self.saved().chain(self.drafts()).chain(self.found());
        let first = all.map(|(target, _)| target).next();
        match first {
            Some(target) => self.current = target,
            None => self.start_draft(blank()),
        }
    }

    /// The file with all the changes; `None` — there is nothing to save. What can't be saved stops
    /// all of them, and is told by name.
    ///
    /// A new configuration in the form is saved without a change too, and so is a found one when
    /// nothing else has changed: that is what Save is pressed for there.
    pub(crate) fn write(&self) -> Result<Option<ConfigWrite>, (EditingTarget, ConfigFault)> {
        let mut targets = self.unsaved();
        let asked = match self.current {
            EditingTarget::NewDraft(_) => true,
            EditingTarget::AutoCopy(_) => targets.is_empty(),
            EditingTarget::SavedProject(_) => false,
        };
        if asked && !targets.contains(&self.current) {
            targets.push(self.current);
        }
        if targets.is_empty() {
            return Ok(None);
        }
        let mut entries: Vec<_> = self
            .saved
            .iter()
            .map(|config| (config.clone(), config.clone()))
            .collect();
        let mut places = HashMap::new();
        for target in targets {
            let (Some(original), Some(form)) = (self.original(target), self.form_of(target)) else {
                continue;
            };
            if let Some(fault) = form.fault(original) {
                return Err((target, fault));
            }
            let config = form.to_config(original);
            let place = match target {
                EditingTarget::SavedProject(index) => {
                    entries[index].1 = config;
                    index
                }
                _ => {
                    entries.push((original.clone(), config));
                    entries.len() - 1
                }
            };
            places.insert(target, place);
        }
        let place = match self.current {
            EditingTarget::SavedProject(index) => Some(index),
            current => places.get(&current).copied(),
        };
        let select = match (place, self.current) {
            (Some(place), _) => Some(project_id(place)),
            (None, EditingTarget::AutoCopy(index)) => {
                self.auto.get(index).map(|config| config.id.clone())
            }
            (None, _) => None,
        };
        Ok(Some(ConfigWrite {
            baseline_raw: self.baseline_raw.clone(),
            entries,
            select,
        }))
    }

    /// The file without the saved configuration `index`; the changes of the others wait on.
    pub(crate) fn write_without(&self, index: usize) -> ConfigWrite {
        let kept = self.saved.iter().enumerate();
        let kept = kept.filter(|(at, _)| *at != index);
        ConfigWrite {
            baseline_raw: self.baseline_raw.clone(),
            entries: kept
                .map(|(_, config)| (config.clone(), config.clone()))
                .collect(),
            select: None,
        }
    }

    /// [`Self::write`] is on the disk: nothing is left to save.
    pub(crate) fn written(&mut self, written: &ConfigsWritten) {
        self.baseline_raw = written.raw.clone();
        self.saved = written.moved.iter().map(|it| it.now.clone()).collect();
        self.new.clear();
        self.edits.clear();
        let selected = written.selected_id.as_ref();
        let place = self.saved.iter().position(|it| Some(&it.id) == selected);
        self.current = match place {
            Some(place) => EditingTarget::SavedProject(place),
            None => match self.current {
                current @ EditingTarget::AutoCopy(_) => current,
                _ => EditingTarget::SavedProject(0),
            },
        };
    }

    /// The one in the form can be deleted: it is in the file, or it is a new one among others.
    pub(crate) fn can_delete(&self) -> bool {
        match self.current {
            EditingTarget::SavedProject(_) => true,
            EditingTarget::AutoCopy(_) => false,
            EditingTarget::NewDraft(_) => self.saved.len() + self.auto.len() + self.new.len() > 1,
        }
    }

    /// [`Self::write_without`] is on the disk.
    pub(crate) fn deleted(
        &mut self,
        index: usize,
        written: &ConfigsWritten,
        blank: impl FnOnce() -> RunConfig,
    ) {
        self.baseline_raw = written.raw.clone();
        self.saved = written.moved.iter().map(|it| it.now.clone()).collect();
        self.forget(EditingTarget::SavedProject(index));
        self.select_first(blank);
    }
}

/// How many arguments of the person's own the `saved` configuration of a mark has: it starts the
/// same program with the mark's arguments, in their order, in the same folder.
fn added_to(saved: &RunConfig, mark: &RunConfig) -> Option<usize> {
    let words = |config: &RunConfig| match config.args.is_empty() {
        true => flux_run::split_command_line(&config.command).ok(),
        false => Some((config.command.clone(), config.args.clone())),
    };
    let folder = |config: &RunConfig| {
        let folder = config.cwd.as_deref().map(str::trim);
        let folder = folder.filter(|folder| !folder.is_empty());
        folder.unwrap_or(PROJECT_ROOT).to_string()
    };
    let ((program, own), (same, its)) = (words(saved)?, words(mark)?);
    let mut rest = own.iter();
    let kept = its.iter().all(|word| rest.any(|own| own == word));
    (program == same && kept && folder(saved) == folder(mark)).then(|| own.len() - its.len())
}

/// The id of the configuration at `place` in the file.
pub(in crate::run::model::toolbar) fn project_id(place: usize) -> String {
    format!("proj-{}", place + 1)
}
