use std::fmt;

use crate::model::language::GrammarSource;

impl fmt::Debug for GrammarSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GrammarSource::Builtin(name) => f.debug_tuple("Builtin").field(name).finish(),
            GrammarSource::Wasm { name, module } => f
                .debug_struct("Wasm")
                .field("name", name)
                .field("module", module)
                .finish(),
        }
    }
}
