use gpui::Action;

use crate::base::icons::IconName;
use crate::git;
use crate::git::ui::branches::popup::TopAction;
use crate::i18n::tr;

impl TopAction {
    pub(in crate::git::ui::branches::popup) const ALL: [TopAction; 5] = [
        TopAction::UpdateProject,
        TopAction::Commit,
        TopAction::Push,
        TopAction::NewBranch,
        TopAction::CheckoutRevision,
    ];

    pub(in crate::git::ui::branches::popup) fn label(self) -> &'static str {
        match self {
            TopAction::UpdateProject => tr("Update Project…"),
            TopAction::Commit => tr("Commit…"),
            TopAction::Push => tr("Push…"),
            TopAction::NewBranch => tr("New Branch…"),
            TopAction::CheckoutRevision => tr("Checkout Tag or Revision…"),
        }
    }

    pub(in crate::git::ui::branches::popup) fn icon(self) -> IconName {
        match self {
            TopAction::UpdateProject => IconName::Update,
            TopAction::Commit => IconName::Commit,
            TopAction::Push => IconName::Push,
            TopAction::NewBranch => IconName::Plus,
            TopAction::CheckoutRevision => IconName::Tag,
        }
    }

    pub(in crate::git::ui::branches::popup) fn action(self) -> Box<dyn Action> {
        match self {
            TopAction::UpdateProject => Box::new(git::UpdateProject),
            TopAction::Commit => Box::new(git::Commit),
            TopAction::Push => Box::new(git::Push),
            TopAction::NewBranch => Box::new(git::NewBranch),
            TopAction::CheckoutRevision => Box::new(git::CheckoutRevision),
        }
    }
}
