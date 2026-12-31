use crate::model::launching::GoCommand;

/// Keys of the build that stand alone. Others have a value.
const BUILD_ALONE: &[&str] = &[
    "-race",
    "-msan",
    "-asan",
    "-a",
    "-modcacherw",
    "-linkshared",
];

const BUILD: &[&str] = &[
    "-tags",
    "-mod",
    "-modfile",
    "-overlay",
    "-ldflags",
    "-asmflags",
    "-p",
    "-buildmode",
    "-buildvcs",
    "-compiler",
    "-gccgoflags",
    "-toolexec",
    "-pgo",
    "-installsuffix",
];

/// Keys of the test program that stand alone.
const TEST_ALONE: &[&str] = &["-v", "-short", "-failfast", "-benchmem"];

const TEST: &[&str] = &[
    "-run",
    "-skip",
    "-bench",
    "-benchtime",
    "-count",
    "-cpu",
    "-parallel",
    "-shuffle",
];

/// Keys a debugger does without: what they are for would only be in its way.
const LEFT_ALONE: &[&str] = &[
    "-json",
    "-trimpath",
    "-cover",
    "-x",
    "-work",
    "-n",
    "-fullpath",
];

const LEFT: &[&str] = &[
    "-timeout",
    "-gcflags",
    "-o",
    "-exec",
    "-vet",
    "-covermode",
    "-coverpkg",
    "-coverprofile",
    "-cpuprofile",
    "-memprofile",
    "-blockprofile",
    "-mutexprofile",
    "-trace",
    "-outputdir",
];

impl GoCommand {
    pub(crate) fn of(args: &[String]) -> Option<Self> {
        let test = match args.first()?.as_str() {
            "run" => false,
            "test" => true,
            _ => return None,
        };
        let mut command = Self {
            test,
            ..Self::default()
        };
        let mut rest = args[1..].iter();
        while let Some(arg) = rest.next() {
            if !arg.starts_with('-') || arg == "-" {
                command.packages.push(arg.clone());
                // `go run main.go more.go args`, `go run ./cmd/app args`.
                if !test {
                    let more = rest.clone().take_while(|it| {
                        arg.ends_with(".go") && it.ends_with(".go") && !it.starts_with('-')
                    });
                    let count = more.count();
                    command.packages.extend(rest.by_ref().take(count).cloned());
                    command.args.extend(rest.cloned());
                    return Some(command);
                }
                continue;
            }
            if test && ["-args", "--args"].contains(&arg.as_str()) {
                command.args.extend(rest.cloned());
                break;
            }
            command.key(arg, &mut rest);
        }
        Some(command)
    }

    fn key<'a>(&mut self, arg: &str, rest: &mut impl Iterator<Item = &'a String>) {
        // Go takes `--run` for `-run`, and `-test.run` is what the test program calls it itself.
        let arg = match arg.starts_with("--") {
            true => &arg[1..],
            false => arg,
        };
        let (key, inline) = match arg.split_once('=') {
            Some((key, value)) => (key, Some(value.to_string())),
            None => (arg, None),
        };
        let short = key.strip_prefix("-test.").map(|name| format!("-{name}"));
        let key = short.as_deref().unwrap_or(key);
        let alone = [BUILD_ALONE, TEST_ALONE, LEFT_ALONE]
            .iter()
            .any(|keys| keys.contains(&key));
        let known = [BUILD, TEST, LEFT].iter().any(|keys| keys.contains(&key));
        let value = match inline {
            None if !alone && (known || key == "-C") => rest.next().cloned(),
            inline => inline,
        };
        let joined = |key: &str| match &value {
            Some(value) => format!("{key}={value}"),
            None => key.to_string(),
        };
        if key == "-C" {
            self.folder = value;
        } else if BUILD.contains(&key) || BUILD_ALONE.contains(&key) {
            self.build.push(joined(key));
        } else if TEST.contains(&key) || TEST_ALONE.contains(&key) {
            self.args.push(joined(&format!("-test.{}", &key[1..])));
        } else if !LEFT.contains(&key) && !LEFT_ALONE.contains(&key) {
            // Its own, of the tests themselves.
            self.args.push(joined(key));
        }
    }

    /// The keys of the build in one line, as Delve takes them.
    pub(crate) fn build_flags(&self) -> String {
        let quoted = |flag: &String| match flag.contains([' ', '"', '\'']) {
            true if flag.contains('\'') => format!("\"{flag}\""),
            true => format!("'{flag}'"),
            false => flag.clone(),
        };
        self.build.iter().map(quoted).collect::<Vec<_>>().join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_go_to_the_build_or_to_the_program() {
        for (command, folder, packages, build, args) in [
            ("go run .", "", ".", "", ""),
            (
                "go run ./cmd/app --port 80 .",
                "",
                "./cmd/app",
                "",
                "--port 80 .",
            ),
            (
                "go run main.go util.go in.txt",
                "",
                "main.go util.go",
                "",
                "in.txt",
            ),
            (
                "go run -C svc -tags dev -race -ldflags '-X main.v=1' . -v",
                "svc",
                ".",
                "-tags=dev -race '-ldflags=-X main.v=1'",
                "-v",
            ),
            ("go test", "", "", "", ""),
            (
                "go test -json -v -run ^TestA$/^b$ -count=1 -timeout 30s ./svc",
                "",
                "./svc",
                "",
                "-test.v -test.run=^TestA$/^b$ -test.count=1",
            ),
            (
                "go test --tags it ./a ./b -test.short -args -slow x",
                "",
                "./a ./b",
                "-tags=it",
                "-test.short -slow x",
            ),
            ("go test . -update", "", ".", "", "-update"),
        ] {
            let (_, words) = flux_run::split_command_line(command).unwrap();
            let taken = GoCommand::of(&words).unwrap();
            assert_eq!(
                taken.folder.clone().unwrap_or_default(),
                folder,
                "{command}"
            );
            assert_eq!(taken.packages.join(" "), packages, "{command}");
            assert_eq!(taken.build_flags(), build, "{command}");
            assert_eq!(taken.args.join(" "), args, "{command}");
            assert_eq!(taken.test, command.starts_with("go test"));
        }
        assert_eq!(GoCommand::of(&["build".to_string()]), None);
    }
}
