//! The names of the groups of variables. A debugger has a few words of its own for them, which are
//! said in the user's language; what it adds to them, the name of a function, stays.

use flux_dap::ScopeKind;

use crate::i18n::tr;

/// `Local: total`, `Closure (total)` and `Globals (package main)`, or a word alone.
pub(crate) fn scope_name(kind: ScopeKind, name: &str) -> String {
    let parts = [": ", " ("].into_iter().find_map(|mark| {
        let word = known(kind, name.split_once(mark)?.0)?;
        Some((word, &name[name.find(mark)?..]))
    });
    match parts {
        Some((word, rest)) => format!("{word}{rest}"),
        None => known(kind, name).unwrap_or(name).to_string(),
    }
}

fn known(kind: ScopeKind, word: &str) -> Option<&'static str> {
    Some(match (kind, word) {
        (ScopeKind::Locals, "Local" | "Locals" | "locals") => tr("Locals"),
        (ScopeKind::Arguments, "Arguments" | "Args" | "arguments") => tr("Arguments"),
        (ScopeKind::Registers, "Registers") => tr("Registers"),
        (_, "Global" | "Globals" | "globals") => tr("Globals"),
        (_, "Static" | "Statics") => tr("Statics"),
        (_, "Closure") => tr("Closure"),
        (_, "Block") => tr("Block"),
        (_, "Catch Block") => tr("Catch Block"),
        (_, "With Block") => tr("With Block"),
        (_, "Eval") => tr("Eval Code"),
        (_, "Script") => tr("Script"),
        (_, "Module") => tr("Module"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_of_the_debugger_is_ours_and_the_function_is_its_own() {
        let local = |name| scope_name(ScopeKind::Locals, name);
        assert_eq!(local("Local"), "Locals");
        assert_eq!(local("Local: total"), "Locals: total");
        assert_eq!(local("Block: total"), "Block: total");
        assert_eq!(local("Catch Block: Shop.total"), "Catch Block: Shop.total");
        // One kind for another: nothing is guessed.
        assert_eq!(scope_name(ScopeKind::Other, "Local"), "Local");

        let other = |name| scope_name(ScopeKind::Other, name);
        assert_eq!(other("Global"), "Globals");
        assert_eq!(other("Globals (package main)"), "Globals (package main)");
        assert_eq!(other("Eval: run"), "Eval Code: run");
        assert_eq!(other("Closure (a: b)"), "Closure (a: b)");
        assert_eq!(other("Wasm-expression-stack"), "Wasm-expression-stack");
        assert_eq!(other("Orders: 4 (new)"), "Orders: 4 (new)");
        assert_eq!(other(""), "");
    }
}
