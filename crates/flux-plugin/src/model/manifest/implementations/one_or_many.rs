use crate::model::manifest::OneOrMany;

impl OneOrMany {
    pub(in crate::model::manifest) fn into_vec(self) -> Vec<String> {
        match self {
            OneOrMany::One(one) => vec![one],
            OneOrMany::Many(many) => many,
        }
    }
}
