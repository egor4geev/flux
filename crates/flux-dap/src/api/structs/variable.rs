use super::variables_ref::VariablesRef;

/// A variable, a field, an element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    /// As the adapter writes it; a long one is cut.
    pub value: String,
    pub type_name: Option<String>,
    /// It has parts to look into.
    pub children: Option<VariablesRef>,
    /// How many of the parts go by their number: a long list is read by pages.
    pub indexed: Option<usize>,
    /// The expression that names it in the program: what a watch or a copy takes.
    pub expression: Option<String>,
    /// It is computed when it is looked at: a getter.
    pub lazy: bool,
    /// Not of the program's own making: a method, a prototype, a static field.
    pub internal: bool,
}
