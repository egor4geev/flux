use crate::workspace::run_tools::Values;

/// These decide what program there is and what it loads: a value is as much of the command as its
/// words are. Nobody keeps a secret in them.
const DECIDING: [&str; 25] = [
    "PATH",
    "NODE_OPTIONS",
    "NODE_PATH",
    "PYTHONPATH",
    "PYTHONHOME",
    "PYTHONSTARTUP",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "RUSTC",
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO",
    "GOFLAGS",
    "RUBYOPT",
    "PERL5OPT",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "BASH_ENV",
    "ENV",
    "SHELL",
    // Which files the login shell reads before the program.
    "ZDOTDIR",
    "HOME",
];

/// Windows doesn't tell `Path` from `PATH`. Cargo's settings have a variable each, some with the
/// platform in the name: `CARGO_BUILD_RUSTC_WRAPPER`, `CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER`.
fn decides(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let of_cargo = ["CARGO_BUILD_", "CARGO_TARGET_"];
    DECIDING.contains(&name.as_str()) || of_cargo.iter().any(|it| name.starts_with(it))
}

/// `KEY, NODE_OPTIONS=--require ./x.js`; none — there are no variables.
pub(in crate::workspace::run_tools) fn variables_words(
    variables: &[(String, String)],
    values: Values,
) -> Option<String> {
    let words = variables.iter().map(|(name, value)| match values {
        Values::Deciding if decides(name) => format!("{name}={}", value.escape_debug()),
        _ => name.clone(),
    });
    let words: Vec<String> = words.collect();
    (!words.is_empty()).then(|| words.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_told_only_when_it_decides_what_runs() {
        let variables = [
            ("TOKEN", "secret"),
            ("NODE_OPTIONS", "--require ./x.js"),
            ("Path", "/evil\n/bin"),
            ("NODE_OPTIONS_2", "secret"),
        ];
        let variables = variables.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let words = |values| variables_words(&variables, values);
        assert_eq!(
            words(Values::Deciding).unwrap(),
            "TOKEN, NODE_OPTIONS=--require ./x.js, Path=/evil\\n/bin, NODE_OPTIONS_2"
        );
        assert_eq!(
            words(Values::None).unwrap(),
            "TOKEN, NODE_OPTIONS, Path, NODE_OPTIONS_2"
        );
        let of_cargo = ["CARGO_BUILD_RUSTFLAGS", "CARGO_TARGET_X86_64_RUNNER"];
        for name in DECIDING.into_iter().chain(of_cargo) {
            let one = [(name.to_lowercase(), "shown".to_owned())];
            let words = variables_words(&one, Values::Deciding).unwrap();
            assert!(words.ends_with("=shown"), "{words}");
        }
        assert_eq!(variables_words(&[], Values::Deciding), None);
    }
}
