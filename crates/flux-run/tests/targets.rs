//! What can be run in a file: the marks, their names and commands, language by language.

use std::fs;
use std::path::Path;

use flux_run::{FileTargets, RunKind, TargetKind, TestId, detect_targets, may_have_targets};
use tempfile::{TempDir, tempdir};

fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn look(dir: &TempDir, file: &str, text: &str) -> FileTargets {
    let path = dir.path().join(file);
    assert!(may_have_targets(&path), "{file}");
    let targets = detect_targets(dir.path(), &path, text);
    // Cut anywhere, the text is still read.
    for (at, _) in text.char_indices() {
        detect_targets(dir.path(), &path, &text[..at]);
    }
    targets
}

/// `line-end kind path: command` of every mark.
fn marks(targets: &FileTargets) -> Vec<String> {
    targets
        .targets
        .iter()
        .map(|target| {
            let kind = match target.kind {
                TargetKind::Main => "main",
                TargetKind::Test => "test",
                TargetKind::Suite => "suite",
                TargetKind::Script => "script",
            };
            let path = match &target.test {
                Some(test) => test.path.join(" > "),
                None => target.name.clone(),
            };
            let command = target.config.display_command();
            format!("{}-{} {kind} {path}: {command}", target.line, target.end)
        })
        .collect()
}

/// The command and the folder of all the tests of the file.
fn all(targets: &FileTargets) -> (String, String) {
    let all = targets.all_tests.as_ref().expect("tests");
    let folder = all.config.cwd.clone().unwrap_or_default();
    (all.config.display_command(), folder)
}

const WORKSPACE: &str = "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"tools\"]\n";
const CORE: &str = "[package]\nname = \"orbit-core\"\n";

fn rust_project() -> TempDir {
    project(&[
        ("Cargo.toml", WORKSPACE),
        ("crates/core/Cargo.toml", CORE),
        ("crates/core/src/lib.rs", "mod parser;"),
        ("crates/core/src/main.rs", ""),
        ("crates/core/src/bin/x/main.rs", ""),
        ("crates/core/examples/demo.rs", ""),
        ("crates/core/benches/speed.rs", ""),
        ("crates/core/tests/api.rs", ""),
        ("tools/gen/Cargo.toml", "[package]\nname = \"gen\"\n"),
        ("tools/gen/src/main.rs", ""),
        ("virtual/Cargo.toml", "[workspace]\n"),
    ])
}

#[test]
fn rust_tests_and_their_modules() {
    let dir = rust_project();
    let text = r##"fn helper() {}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads() {
        assert!('{' != '"' && r#""}"# != "}" /* } /* */ } */);
    }

    #[tokio::test(
        flavor = "multi_thread",
    )]
    #[ignore = "slow"]
    pub(crate) async fn waits() {}

    mod r#deep { #[test_case(1; "one")] fn cases(x: [u8; 2]) where u8: Copy {
    } }

    #[rstest]
    #[case(1)]
    fn many(#[case] x: u8) {}
    #[rstest]
    fn one(#[from(y)] x: u8) {}
}
mod empty { fn main() {} }
"##;
    let found = look(&dir, "crates/core/src/parser.rs", text);
    let run = "cargo test -p orbit-core --lib --";
    assert_eq!(
        marks(&found),
        [
            format!("2-24 suite parser > tests: {run} parser::tests::"),
            format!("6-8 test parser > tests > reads: {run} --exact parser::tests::reads"),
            format!(
                "14-14 test parser > tests > waits: {run} --exact --include-ignored parser::tests::waits"
            ),
            format!("16-17 suite parser > tests > r#deep: {run} 'parser::tests::r#deep::'"),
            format!("21-21 test parser > tests > many: {run} parser::tests::many::"),
            format!("23-23 test parser > tests > one: {run} --exact parser::tests::one"),
        ]
    );
    let test = found.targets[1].test.clone();
    let id = TestId::new("crates/core/src/lib.rs", ["parser", "tests", "reads"]);
    assert_eq!(test, Some(id));
    let whole = format!("{run} parser::");
    assert_eq!(all(&found), (whole, "${projectRoot}".into()));
    assert!(
        look(&dir, "crates/core/src/parser.rs", "fn main() {}")
            .all_tests
            .is_none()
    );
}

#[test]
fn rust_strings_comments_and_macros_are_no_tests() {
    let dir = rust_project();
    let text = r##"
const A: &str = "#[test] fn a() {}";
// #[test] fn b() {}
/* #[test]
fn c() {} */
macro_rules! make { ($name:ident) => { #[test] fn $name() {} #[test] fn d() {} } }
make! { #[test] fn e() {} }
#[cfg(test)] fn f() {}
#[test_only] fn g() {}
trait T { #[test] fn h(); }
proptest! { #[test] fn real(x in 0..1) {} }
"##;
    let found = look(&dir, "crates/core/src/lib.rs", text);
    assert_eq!(
        marks(&found),
        ["10-10 test real: cargo test -p orbit-core --lib -- --exact real"]
    );
    assert_eq!(all(&found).0, "cargo test -p orbit-core --lib");
    // A function that is being typed takes no other with it.
    let text = "mod tests {\n #[test]\n fn a() { if x { \n #[test]\n fn b() {}\n}\n#[test\nfn c() {}\n#[test]\nfn d() {}";
    let found = look(&dir, "crates/core/src/lib.rs", text);
    let names: Vec<_> = found.targets.iter().map(|target| &target.name).collect();
    assert_eq!(names, ["tests", "a", "b", "d"]);
}

#[test]
fn rust_modules_run_only_their_own_tests() {
    let dir = rust_project();
    let module = |inside: &str| {
        let text = format!("#[cfg(test)]\nmod tests {{\n{inside}\n}}\n");
        let found = look(&dir, "crates/core/src/parser.rs", &text);
        let suite = found.targets[0].config.display_command();
        let run = "cargo test -p orbit-core --lib -- ";
        let cut = |command: String| command.strip_prefix(run).unwrap().to_string();
        (cut(suite), cut(all(&found).0))
    };
    let two = "#[test] fn a() { make! { x } }\n#[test] #[ignore] fn b() {}";
    let names = "--exact parser::tests::a parser::tests::b".to_string();
    assert_eq!(module(two), (names.clone(), names.clone()));
    let plain = "const A: &[u8] = &vec![1];\n#[fixture] fn x() {}\nmacro_rules! m { () => {} }";
    assert_eq!(
        module(&format!("{plain}\n{two}")),
        (names.clone(), names.clone())
    );
    let by_name = ("parser::tests::".to_string(), "parser::".to_string());
    for made in [
        "make! { x }",
        "my::make!(x);",
        "#[gtest] fn c() {}",
        "#[test_case(1)] fn c(x: u8) {}",
    ] {
        assert_eq!(module(&format!("{two}\n{made}")), by_name, "{made}");
    }
    assert_eq!(
        module(&format!("{two}\nmod more;")),
        (by_name.0.clone(), names)
    );
    let many = |count: usize| -> String {
        (0..count)
            .map(|at| format!("#[test]fn t{at}(){{}}\n"))
            .collect()
    };
    assert_eq!(module(&many(100)).0.split(' ').count(), 101);
    assert_eq!(module(&many(101)), by_name);
}

#[test]
fn rust_programs() {
    let dir = rust_project();
    let text = "use a;\n#[tokio::main]\nasync fn main() {\n}\n";
    for (file, command) in [
        ("src/main.rs", "cargo run -p orbit-core --bin orbit-core"),
        ("src/bin/x/main.rs", "cargo run -p orbit-core --bin x"),
        ("examples/demo.rs", "cargo run -p orbit-core --example demo"),
        (
            "benches/speed.rs",
            "cargo bench -p orbit-core --bench speed",
        ),
    ] {
        let found = look(&dir, &format!("crates/core/{file}"), text);
        assert_eq!(marks(&found), [format!("2-3 main main: {command}")]);
        assert!(found.all_tests.is_none());
        assert_eq!(found.targets[0].config.kind, RunKind::App);
    }
    for file in ["src/lib.rs", "src/parser.rs", "tests/api.rs", "build.rs"] {
        let found = look(&dir, &format!("crates/core/{file}"), text);
        assert!(found.targets.is_empty(), "{file}");
    }
    let nested = "impl A { fn main() {} }\nfn a() { fn main() {} }\nextern \"C\" { fn main(); }";
    assert!(
        look(&dir, "crates/core/src/main.rs", nested)
            .targets
            .is_empty()
    );
    let test = look(&dir, "crates/core/tests/api.rs", "#[test]\nfn a() {}");
    assert_eq!(
        marks(&test),
        ["1-1 test a: cargo test -p orbit-core --test api -- --exact a"]
    );
    // Outside of the workspace cargo is called from the package.
    let own = look(&dir, "tools/gen/src/main.rs", text);
    assert_eq!(own.targets[0].config.cwd.as_deref(), Some("tools/gen"));
    assert!(look(&dir, "virtual/src/main.rs", text).targets.is_empty());
}

#[test]
fn javascript_runners() {
    let dir = project(&[
        (
            "package.json",
            r#"{"devDependencies":{"jest":"30"},"packageManager":"pnpm@9.1.0"}"#,
        ),
        (
            "site/package.json",
            r#"{"scripts":{"test":"vitest --run"}}"#,
        ),
        ("site/package-lock.json", ""),
        (
            "web/package.json",
            r#"{"scripts":{"test":"node --import tsx --test --watch"}}"#,
        ),
        ("web/yarn.lock", ""),
        ("lib/package.json", "{}"),
    ]);
    let text = "describe('a.b', () => {\n  it(\"it's (1)\", () => {})\n})\n";
    for (file, group, test, folder) in [
        (
            "site/src/a.test.ts",
            r"npx vitest run src/a.test.ts -t '^ ?a\.b '",
            r#"npx vitest run src/a.test.ts -t "^ ?a\\.b it's \\(1\\)\$""#,
            "site",
        ),
        (
            "lib/__tests__/a.js",
            r"pnpm jest --runTestsByPath lib/__tests__/a.js -t '^a\.b '",
            r#"pnpm jest --runTestsByPath lib/__tests__/a.js -t "^a\\.b it's \\(1\\)\$""#,
            "${projectRoot}",
        ),
    ] {
        let found = look(&dir, file, text);
        assert_eq!(
            marks(&found),
            [
                format!("0-2 suite a.b: {group}"),
                format!("1-1 test a.b > it's (1): {test}")
            ]
        );
        assert_eq!(found.targets[1].test.as_ref().unwrap().scope, file);
        assert_eq!(all(&found).1, folder);
    }
    let node = format!("import {{ it }} from 'node:test'\n{text}");
    let found = look(&dir, "web/a.ts", &node);
    assert_eq!(
        marks(&found)[0],
        r"1-3 suite a.b: node --import tsx --test --test-name-pattern '^a\.b$' a.ts"
    );
    assert_eq!(
        all(&found),
        ("node --import tsx --test a.ts".into(), "web".into())
    );
    // No runner, another runner, not a file of tests.
    let other = format!("import {{ test }} from '@playwright/test'\n{text}");
    for (file, text) in [
        ("web/a.test.ts", other.as_str()),
        ("site/src/a.ts", text),
        ("site/node_modules/x/a.test.js", text),
        (
            "site/src/b.ts",
            "// vitest\nconst a = 'vitest'; describe('a', () => {})",
        ),
    ] {
        assert!(look(&dir, file, text).targets.is_empty(), "{file}");
    }
    let bare = project(&[("package.json", "{}")]);
    assert!(look(&bare, "a.test.js", text).targets.is_empty());
    let node = "import test from 'node:test'\ntest('a', () => {})";
    let alone = project(&[]);
    assert_eq!(all(&look(&alone, "x/a.js", node)).0, "node --test x/a.js");
}

#[test]
fn javascript_calls() {
    let dir = project(&[("package.json", r#"{"devDependencies":{"vitest":"3"}}"#)]);
    let text = r#"import { it } from "vitest"
// it("comment", () => {})
const s = "it('string', () => {})", r = /it("/, t = `${it("template", 1)}`
describe.each<Row<A>>([[1, 2]])("adds %i + %i", (a) => {
  it.only.skip(`of ${a} \`x\``, async () => {
    expect(x).toBe({ a: 1 })
  })
  test.each`a | b
  ${1} | ${2}`("sum $a", () => {})
})
describe(Price, function () {
  it.skipIf(!x)("a" + b, () => {}); it('second', () => {})
  it.todo("later")
})
re.test("text"); foo.it("x", 1); function test(a) {}; test.beforeEach("x", 1)
test(() => {}); it
suite("open", () => {
  test("last", (
"#;
    let found = look(&dir, "a.test.ts", text);
    let names: Vec<_> = marks(&found)
        .into_iter()
        .map(|mark| mark.split(": npx").next().unwrap().to_string())
        .collect();
    assert_eq!(
        names,
        [
            "3-9 suite adds %i + %i",
            "4-6 test adds %i + %i > of ${a} `x`",
            "7-8 test adds %i + %i > sum $a",
            "10-13 suite ${Price}",
            "11-11 test ${Price} > ${\"a\" + b}",
            "16-17 suite open",
            "17-17 test open > last",
        ]
    );
    let pattern = found.targets[1].config.args.last().unwrap();
    assert_eq!(pattern, r"^ ?adds .* \+ .* of .* `x`$");
    let id = found.targets[1].test.clone().unwrap();
    assert!(id.contains(&TestId::new("a.test.ts", ["adds 1 + 2", "of 5 `x`"])));
}

#[test]
fn node_subtests() {
    let dir = project(&[]);
    let text = r#"const { test } = require("node:test")
test("outer", { skip: false }, async (t) => {
  await t.test("inner", async t2 => { t2.test("deep", () => {}) })
  other.test("no", () => {})
  /x/.test("no")
})
"#;
    let found = look(&dir, "a.cjs", text);
    assert_eq!(
        marks(&found),
        [
            "1-5 test outer: node --test --test-name-pattern '^outer$' a.cjs",
            "2-2 test outer > inner: node --test --test-name-pattern '^outer inner$' a.cjs",
        ]
    );
}

#[cfg(unix)]
#[test]
fn python_tests_and_programs() {
    let dir = project(&[
        ("py/pyproject.toml", "[tool.pytest]"),
        ("py/.venv/bin/python", ""),
        ("py/sub/setup.py", ""),
        ("free/a.py", ""),
    ]);
    let text = r#"import x
"""
def test_in_text(): pass
"""
# def test_comment(): pass
def helper():
    def test_nested(): pass

@pytest.mark.parametrize(
    "x", [1, 2],
)
async def test_axis(
    x,
):
    y = """
text at the edge
"""
    assert x, \
  y

class TestOrbit(Base):
    limit = 1

    def test_zero(self): pass
    def helper(self): pass

class Cases(unittest.TestCase):
    class TestInner:
        def test_deep(self):
            if x:
                pass
class Plain:
    def test_not(self): pass
class TestEmpty: pass
if __name__ == "__main__":
    main()
"#;
    let found = look(&dir, "py/tests/test_orbit.py", text);
    let run = ".venv/bin/python -m pytest tests/test_orbit.py";
    assert_eq!(
        marks(&found),
        [
            format!("11-18 test test_axis: {run}::test_axis"),
            format!("20-24 suite TestOrbit: {run}::TestOrbit"),
            format!("23-23 test TestOrbit > test_zero: {run}::TestOrbit::test_zero"),
            format!("26-30 suite Cases: {run}::Cases"),
            format!("27-30 suite Cases > TestInner: {run}::Cases::TestInner"),
            format!("28-30 test Cases > TestInner > test_deep: {run}::Cases::TestInner::test_deep"),
            "34-35 main main: .venv/bin/python tests/test_orbit.py".into(),
        ]
    );
    assert_eq!(all(&found), (run.into(), "py".into()));
    let main = "if '__main__' == __name__: run()";
    // Without pytest.
    let text = "class A(unittest.TestCase):\n  def test_x(self): pass\n";
    let run = "python3 -m unittest free.test_a";
    let found = look(&dir, "free/test_a.py", text);
    assert_eq!(
        marks(&found),
        [
            format!("0-1 suite A: {run}.A"),
            format!("1-1 test A > test_x: {run}.A.test_x"),
        ]
    );
    assert_eq!(all(&found), (run.into(), "${projectRoot}".into()));
    let mixed = format!("{text}def test_y(): pass\n");
    let found = look(&dir, "free/test_a.py", &mixed);
    assert_eq!(
        marks(&found)[2],
        "2-2 test test_y: python3 -m pytest free/test_a.py::test_y"
    );
    assert_eq!(all(&found).0, "python3 -m pytest free/test_a.py");
    for (file, text) in [
        ("free/test_a.py", format!("import pytest\n{text}")),
        ("free/a-b/test_a.py", text.to_string()),
    ] {
        assert!(
            all(&look(&dir, file, &text)).0.contains("-m pytest"),
            "{file}"
        );
    }
    let found = look(&dir, "py/sub/app.py", main);
    assert_eq!(marks(&found), ["0-0 main main: ../.venv/bin/python app.py"]);
    let found = look(&dir, "free/a.py", main);
    assert_eq!(marks(&found), ["0-0 main main: python3 free/a.py"]);
    for text in [
        "def test_a(): pass",
        "x = \"__main__\"",
        " if __name__ == '__main__': pass",
    ] {
        assert!(look(&dir, "py/orbit.py", text).targets.is_empty());
    }
}

#[test]
fn go_tests_and_programs() {
    let dir = project(&[("svc/go.mod", "module x")]);
    let text = r#"package main
import "testing"
// func TestComment(t *testing.T) {}
var s = `func TestText(t *testing.T) {}`
func TestMain(m *testing.M) {}
func BenchmarkX(b *testing.B) { b.Run("x", func(b *testing.B) {}) }
func Testing(t *testing.T) {}
func (s *Suite) TestMethod(t *testing.T) {}
func TestTable(t *testing.T) {
	t.Run("large (numbers)", func(t *testing.T) {
		t.Run("a/b", check)
	})
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) { t.Run("unknown", nil) })
	}
	cmd.Run("no", 1)
}
func Test_two(t *testing.T) {
	t.Run("x", 
"#;
    let found = look(&dir, "svc/pkg/a_test.go", text);
    assert_eq!(
        marks(&found),
        [
            "8-16 test TestTable: go test -run '^TestTable$' ./pkg",
            r"9-11 test TestTable > large_(numbers): go test -run '^TestTable$/^large_\(numbers\)$' ./pkg",
            r"10-10 test TestTable > large_(numbers) > a > b: go test -run '^TestTable$/^large_\(numbers\)$/^a$/^b$' ./pkg",
            "17-18 test Test_two: go test -run '^Test_two$' ./pkg",
            "18-18 test Test_two > x: go test -run '^Test_two$/^x$' ./pkg",
        ]
    );
    assert_eq!(found.targets[1].name, "large (numbers)");
    assert_eq!(found.targets[0].test.as_ref().unwrap().scope, "svc/pkg");
    let whole = "go test -run '^(TestTable|Test_two)$' ./pkg";
    assert_eq!(all(&found), (whole.into(), "svc".into()));

    let main = "package main\nfunc main() {\n}\nfunc TestX(t *testing.T) {}";
    let found = look(&dir, "svc/cmd/orbit/main.go", main);
    assert_eq!(marks(&found), ["1-2 main main: go run ./cmd/orbit"]);
    let found = look(&dir, "svc/main.go", main);
    assert_eq!(marks(&found), ["1-2 main main: go run ."]);
    let library = "package orbit\nfunc main() {}";
    assert!(look(&dir, "svc/orbit.go", library).targets.is_empty());
}

#[test]
fn go_files_built_only_for_some() {
    let dir = project(&[("svc/go.mod", "module x")]);
    let (own, other) = match std::env::consts::OS {
        "macos" => ("darwin", "linux"),
        "windows" => ("windows", "linux"),
        _ => ("linux", "windows"),
    };
    let main = "package main\nfunc main() {}\n";
    let test = "package x\nfunc TestA(t *testing.T) {}\n";
    let usual = Some("go test -run '^TestA$' ./it");
    let tagged = Some("go test -tags integration -run '^TestA$' ./it");
    for (file, above, text, command) in [
        (
            "svc/it/gen.go",
            "//go:build ignore\n\n",
            main,
            Some("go run ./it/gen.go"),
        ),
        (
            "svc/it/gen.go",
            "// Gen.\n// +build ignore\n\n",
            main,
            Some("go run ./it/gen.go"),
        ),
        (
            "svc/it/gen.go",
            "//go:build tools\n\n",
            main,
            Some("go run -tags tools ./it"),
        ),
        (
            "svc/it/a_test.go",
            "/* (c)\n */\n//go:build integration\n",
            test,
            tagged,
        ),
        ("svc/it/a_test.go", "//go:build ignore\n", test, None),
        (
            "svc/it/a_test.go",
            &format!("//go:build {own}\n"),
            test,
            usual,
        ),
        (
            "svc/it/a_test.go",
            &format!("//go:build {other}\n"),
            test,
            None,
        ),
        ("svc/it/a_test.go", "//go:build go1.21\n", test, usual),
        // The name says it too; its first word is only a name.
        (&format!("svc/it/a_{own}_test.go"), "", test, usual),
        (&format!("svc/it/a_{other}_test.go"), "", test, None),
        (&format!("svc/it/a_{own}_s390x_test.go"), "", test, None),
        (&format!("svc/it/{other}_test.go"), "", test, usual),
        ("svc/it/a_test.go", "//go:build cgo\n", test, usual),
        ("svc/it/a_test.go", "//go:build e2e && !race\n", test, None),
        ("svc/it/a_test.go", "// +build e2e,linux\n\n", test, None),
        (
            "svc/it/a_test.go",
            "// +build e2e\n// +build x\n\n",
            test,
            None,
        ),
    ] {
        let found = look(&dir, file, &format!("{above}{text}"));
        let commands: Vec<_> = (found.targets.iter())
            .map(|target| target.config.display_command())
            .collect();
        assert_eq!(commands.first().map(String::as_str), command, "{above}");
        assert_eq!(
            found.all_tests.is_some(),
            command.is_some() && text == test,
            "{above}"
        );
    }
    let below = format!("{test}//go:build integration\n");
    let found = look(&dir, "svc/it/a_test.go", &below);
    assert_eq!(all(&found).0, "go test -run '^(TestA)$' ./it");
}

#[cfg(unix)]
#[test]
fn cmake_folders_and_names() {
    let text = "int main() {}\n";
    for (setting, name, program) in [
        ("${CMAKE_SOURCE_DIR}/bin", "orbit", Some("bin/orbit")),
        (
            "\"${PROJECT_SOURCE_DIR}/out/bin\"",
            "orbit",
            Some("out/bin/orbit"),
        ),
        ("${PROJECT_SOURCE_DIR}", "orbit", Some("./orbit")),
        (
            "${PROJECT_BINARY_DIR}/bin",
            "a.b_c+d-e",
            Some("build/bin/a.b_c+d-e"),
        ),
        ("${OUT}/bin", "orbit", None),
        ("bin", "orbit", None),
        ("${CMAKE_BINARY_DIR}/$<CONFIG>", "orbit", None),
        ("${CMAKE_BINARY_DIR}", "a;b", None),
        ("${CMAKE_BINARY_DIR}", "${NAME}", None),
        ("${CMAKE_BINARY_DIR}", "x$(id)", None),
    ] {
        let lists = format!(
            "project(p)\nset(CMAKE_RUNTIME_OUTPUT_DIRECTORY {setting})\nadd_executable({name} main.c)"
        );
        let dir = project(&[("CMakeLists.txt", &lists)]);
        let found = look(&dir, "main.c", text);
        let commands: Vec<_> = (found.targets.iter())
            .map(|target| target.config.display_command())
            .collect();
        assert_eq!(
            commands.first().map(String::as_str),
            program,
            "{setting} {name}"
        );
    }
}

#[cfg(unix)]
#[test]
fn c_programs_that_can_be_built() {
    let dir = project(&[
        (
            "make/Makefile",
            "run: orbit\n\t./orbit\norbit: main.c util.o\n\tcc\n",
        ),
        (
            "only/Makefile",
            "SRC=$(wildcard *.c)\nrun: $(SRC)\n\tcc && ./a\n",
        ),
        ("none/Makefile", "all: main.c\n\tcc\n.PHONY: all\n"),
        (
            "cm/CMakeLists.txt",
            "project(orbit C) # (x)\nset(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)\nadd_subdirectory(app)",
        ),
        (
            "cm/app/CMakeLists.txt",
            "set(SRC\n main.cpp\n)\nadd_executable(other x.c)\nadd_executable(${PROJECT_NAME} ${SRC})",
        ),
        (
            "flat/CMakeLists.txt",
            "PROJECT(a)\nfile(GLOB S *.c)\nadd_executable(tool ${S})",
        ),
        ("flat/build/CMakeCache.txt", ""),
    ]);
    let text = "#include <x>\n// int main() {}\n#if A\nvoid f() {\n#else\nvoid f(int) {\n#endif\n}\nint main(int argc, char **argv)\n{\n  return '}';\n}\n";
    for (file, before, program, folder) in [
        ("make/main.c", Some("make orbit"), "./orbit", "make"),
        ("make/util.c", Some("make orbit"), "./orbit", "make"),
        ("only/x.c", None, "make run", "only"),
        (
            "cm/app/main.cpp",
            Some("sh -c 'cmake -S . -B build && cmake --build build --target orbit'"),
            "build/bin/orbit",
            "cm",
        ),
        (
            "flat/x.c",
            Some("cmake --build build --target tool"),
            "build/tool",
            "flat",
        ),
    ] {
        let found = look(&dir, file, text);
        assert_eq!(
            marks(&found),
            [format!("8-11 main main: {program}")],
            "{file}"
        );
        let config = &found.targets[0].config;
        assert_eq!(config.pre_launch.as_deref(), before, "{file}");
        assert_eq!(config.cwd.as_deref(), Some(folder));
    }
    assert!(look(&dir, "none/main.c", text).targets.is_empty());
    assert!(look(&dir, "main.c", text).targets.is_empty());
    let text = "int main(void);\nint x = main (1);\nnamespace a { int main() {} }\n";
    assert!(look(&dir, "make/main.c", text).targets.is_empty());
    let text = "extern \"C\" {\nauto main() -> int {}\n}";
    assert_eq!(look(&dir, "make/main.c", text).targets[0].line, 1);
}

#[test]
fn commands_of_manifests() {
    let dir = project(&[("a/GNUmakefile", ""), ("web/yarn.lock", "")]);
    let text = "X := 1\nrun: app\n\t./app\n%.o: %.c\n.PHONY: run\ntest:\n";
    let found = look(&dir, "Makefile", text);
    assert_eq!(
        marks(&found),
        ["1-2 script run: make run", "5-5 script test: make test"]
    );
    assert_eq!(found.targets[0].config.kind, RunKind::App);
    assert!(found.all_tests.is_none());
    let found = look(&dir, "a/Makefile", text);
    assert_eq!(marks(&found)[0], "1-2 script run: make -f Makefile run");

    let text = "{\n  \"config\": { \"scripts\": { \"no\": \"x\" } },\n  \"scripts\": {\n    \"dev\": \"vite\",\n    \"test:unit\": \"a\", \"-x\": \"b\"\n  }\n}";
    let found = look(&dir, "web/package.json", text);
    assert_eq!(
        marks(&found),
        [
            "3-3 script dev: yarn run dev",
            "4-4 script test:unit: yarn run test:unit"
        ]
    );
    assert_eq!(found.targets[1].config.kind, RunKind::Test);
    assert_eq!(found.targets[1].config.cwd.as_deref(), Some("web"));
    assert!(
        look(&dir, "node_modules/x/package.json", text)
            .targets
            .is_empty()
    );
}

#[test]
fn other_files_have_nothing() {
    for file in [
        "README.md",
        "a.json",
        "Makefile.txt",
        "x.rst",
        "go",
        ".rs/x",
    ] {
        assert!(!may_have_targets(Path::new(file)), "{file}");
    }
    let outside = detect_targets(Path::new("/a"), Path::new("/b/main.rs"), "fn main() {}");
    assert_eq!(outside, FileTargets::default());
}
