use gpui::Action;

use crate as git;
use crate::model::branches::popup::TopAction;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

impl TopAction {
    pub(in crate::model::branches::popup) const ALL: [TopAction; 5] = [
        TopAction::UpdateProject,
        TopAction::Commit,
        TopAction::Push,
        TopAction::NewBranch,
        TopAction::CheckoutRevision,
    ];

    pub(in crate::model::branches::popup) fn label(self) -> &'static str {
        match self {
            TopAction::UpdateProject => tr("Update Project…"),
            TopAction::Commit => tr("Commit…"),
            TopAction::Push => tr("Push…"),
            TopAction::NewBranch => tr("New Branch…"),
            TopAction::CheckoutRevision => tr("Checkout Tag or Revision…"),
        }
    }

    pub(crate) fn icon(self) -> IconName {
        match self {
            TopAction::UpdateProject => IconName::Update,
            TopAction::Commit => IconName::Commit,
            TopAction::Push => IconName::Push,
            TopAction::NewBranch => IconName::Plus,
            TopAction::CheckoutRevision => IconName::Tag,
        }
    }

    pub(crate) fn action(self) -> Box<dyn Action> {
        match self {
            TopAction::UpdateProject => Box::new(git::UpdateProject),
            TopAction::Commit => Box::new(git::Commit),
            TopAction::Push => Box::new(git::Push),
            TopAction::NewBranch => Box::new(git::NewBranch),
            TopAction::CheckoutRevision => Box::new(git::CheckoutRevision),
        }
    }
}
