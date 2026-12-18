use flux_git::FileStatus;

use crate::git::ui::commit::panel::GroupKind;
use crate::i18n::tr;

impl GroupKind {
    pub(in crate::git::ui::commit::panel) fn of(status: FileStatus) -> Self {
        match status {
            FileStatus::Conflicted => GroupKind::Conflicts,
            FileStatus::Untracked => GroupKind::Unversioned,
            _ => GroupKind::Changes,
        }
    }

    pub(in crate::git::ui::commit::panel) fn label(self) -> &'static str {
        match self {
            GroupKind::Conflicts => tr("Merge Conflicts"),
            GroupKind::Claude(_) => "Claude",
            GroupKind::Changes => tr("Changes"),
            GroupKind::Unversioned => tr("Unversioned Files"),
        }
    }
}
