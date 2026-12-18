use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Locales(pub(in crate::model::locales) HashMap<String, HashMap<String, String>>);
