use flux_git::RefKind;

use crate::model::log::commit_actions::CommitAction;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

impl CommitAction {
    /// `several` — more than one commit is chosen.
    pub(crate) fn label(&self, several: bool) -> String {
        let label = match self {
            Self::CopyHash if several => tr("Copy Revision Numbers"),
            Self::CopyHash => tr("Copy Revision Number"),
            Self::CherryPick => tr("Cherry-Pick"),
            Self::CompareWithLocal => tr("Compare with Local"),
            Self::Checkout => tr("Checkout Revision"),
            Self::CheckoutRef(name, _) => return trf("Checkout “{0}”", &[name]),
            Self::NewBranch => tr("New Branch…"),
            Self::NewTag => tr("New Tag…"),
            Self::Reset => tr("Reset Current Branch to Here…"),
            Self::Revert if several => tr("Revert Commits"),
            Self::Revert => tr("Revert Commit"),
            Self::Undo => tr("Undo Commit…"),
            Self::Reword => tr("Edit Commit Message…"),
            Self::Fixup => tr("Fixup Commits"),
            Self::Squash => tr("Squash Commits…"),
            Self::Drop if several => tr("Drop Commits"),
            Self::Drop => tr("Drop Commit"),
            Self::Rebase => tr("Interactively Rebase from Here…"),
            Self::Parent => tr("Go to Parent Commit"),
        };
        label.to_string()
    }

    /// The most used ones have icons; the others only a place for one, so that the menu isn't motley.
    pub(crate) fn icon(&self) -> Option<IconName> {
        Some(match self {
            Self::CopyHash => IconName::Copy,
            Self::CompareWithLocal => IconName::Diff,
            Self::Checkout | Self::CheckoutRef(_, RefKind::Tag) => IconName::Tag,
            Self::CheckoutRef(..) => IconName::Branch,
            Self::NewBranch => IconName::Plus,
            Self::Revert => IconName::Rollback,
            Self::Reword => IconName::Pencil,
            Self::Drop => IconName::Trash,
            Self::Parent => IconName::ArrowDown,
            _ => return None,
        })
    }
}
