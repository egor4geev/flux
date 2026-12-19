use crate::base::ui::motion::{Turn, Unfold};

/// A tree's folders opening and closing, kept by the tree's model: a tree is a `uniform_list`, its
/// rows are recycled and can't keep it themselves. The chevron of a folder the user toggled turns
/// ([`SMOOTH`](crate::base::ui::motion::implementations::motion_tokens::SMOOTH)); the rows a folder the user opened shows unfold — they fade in and drop a few
/// pixels into place, one after another. Keyed by what names a row across refreshes (a path, a
/// row key). What the program opens (a reveal, Expand All) doesn't come here: it simply happens.
pub struct Disclosure<K> {
    pub(in crate::base::ui::motion) turns: Vec<Turn<K>>,
    pub(in crate::base::ui::motion) unfold: Option<Unfold<K>>,
}
