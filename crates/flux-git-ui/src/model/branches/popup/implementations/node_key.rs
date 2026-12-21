use crate::model::branches::popup::NodeKey;

impl NodeKey {
    pub(crate) fn expanded_by_default(&self) -> bool {
        match self {
            NodeKey::Section(_, section) => section.expanded_by_default(),
            NodeKey::Repo(_) | NodeKey::Folder(..) => true,
        }
    }
}
