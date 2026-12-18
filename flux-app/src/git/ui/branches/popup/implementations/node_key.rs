use crate::git::ui::branches::popup::NodeKey;

impl NodeKey {
    pub(in crate::git::ui::branches::popup) fn expanded_by_default(&self) -> bool {
        match self {
            NodeKey::Section(_, section) => section.expanded_by_default(),
            NodeKey::Repo(_) | NodeKey::Folder(..) => true,
        }
    }
}
