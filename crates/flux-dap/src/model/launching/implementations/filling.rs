use std::path::Path;

use flux_run::RunSpec;
use serde_json::{Map, Value};

use crate::model::launching::Filling;

impl Filling {
    pub(crate) fn new(root: &Path, spec: &RunSpec) -> Self {
        // The program of `ruby bin/app.rb -p 80` is the script; of `./build/app -p 80`, itself.
        let is_file = |arg: &String| !arg.starts_with('-') && spec.cwd.join(arg).is_file();
        let script = spec.args.iter().position(is_file);
        let (program, rest) = match script {
            Some(at) => (&spec.args[at], &spec.args[at + 1..]),
            None => (&spec.program, &spec.args[..]),
        };
        let path = spec.cwd.join(program);
        Self {
            root: root.to_path_buf(),
            cwd: spec.cwd.clone(),
            command: spec.program.clone(),
            command_args: spec.args.clone(),
            program: match path.is_file() {
                true => path.to_string_lossy().into_owned(),
                false => program.clone(),
            },
            args: rest.to_vec(),
            env: spec.env.clone(),
            adapter_dir: None,
            port: None,
        }
    }

    /// `value` with the placeholders filled in, in every string it holds.
    pub(crate) fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => self.whole(text).unwrap_or_else(|| self.text(text).into()),
            Value::Array(items) => items.iter().map(|item| self.value(item)).collect(),
            Value::Object(map) => {
                let filled = map
                    .iter()
                    .map(|(key, item)| (key.clone(), self.value(item)));
                Value::Object(filled.collect())
            }
            _ => value.clone(),
        }
    }

    /// The placeholders that are more than a text, when `text` is nothing but one of them.
    fn whole(&self, text: &str) -> Option<Value> {
        match text {
            "{args}" => Some(self.args.clone().into()),
            "{command-args}" => Some(self.command_args.clone().into()),
            "{env}" => {
                let env = self.env.iter().cloned();
                let env: Map<String, Value> = env.map(|(key, it)| (key, it.into())).collect();
                Some(Value::Object(env))
            }
            "{port}" => self.port.map(Value::from),
            _ => None,
        }
    }

    /// Those that are a text, inside another one. Each is looked for in what was written, never in
    /// what another one stood for.
    pub(crate) fn text(&self, text: &str) -> String {
        let path = |path: &Path| path.to_string_lossy().into_owned();
        let mut filled = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            filled.push_str(&rest[..start]);
            rest = &rest[start..];
            let name = rest.find('}').map(|end| &rest[..=end]);
            let known = match name {
                Some("{root}") => Some(path(&self.root)),
                Some("{cwd}") => Some(path(&self.cwd)),
                Some("{command}") => Some(self.command.clone()),
                Some("{program}") => Some(self.program.clone()),
                Some("{adapter-dir}") => self.adapter_dir.as_deref().map(path),
                Some("{port}") => self.port.map(|port| port.to_string()),
                _ => None,
            };
            let taken = match (known, name) {
                (Some(known), Some(name)) => {
                    filled.push_str(&known);
                    name.len()
                }
                _ => {
                    filled.push('{');
                    1
                }
            };
            rest = &rest[taken..];
        }
        filled + rest
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn filling() -> Filling {
        Filling {
            root: PathBuf::from("/p"),
            cwd: PathBuf::from("/p/web"),
            command: "php".into(),
            command_args: vec!["index.php".into(), "-x".into()],
            program: "/p/web/index.php".into(),
            args: vec!["-x".into()],
            env: vec![("PORT".into(), "80".into())],
            adapter_dir: None,
            port: Some(4711),
        }
    }

    #[test]
    fn a_placeholder_alone_becomes_what_it_stands_for() {
        let arguments = json!({
            "program": "{program}",
            "args": "{args}",
            "env": "{env}",
            "port": "{port}",
            "list": ["{cwd}", 1, null],
            "runtime": { "exe": "{command}", "args": "{command-args}" },
        });
        assert_eq!(
            filling().value(&arguments),
            json!({
                "program": "/p/web/index.php",
                "args": ["-x"],
                "env": { "PORT": "80" },
                "port": 4711,
                "list": ["/p/web", 1, null],
                "runtime": { "exe": "php", "args": ["index.php", "-x"] },
            })
        );
    }

    #[test]
    fn inside_a_text_only_the_text_ones_are_filled() {
        let filling = Filling {
            // A folder named as a placeholder is left alone.
            cwd: PathBuf::from("/p/{root}"),
            ..filling()
        };
        assert_eq!(filling.text("--server={port}"), "--server=4711");
        assert_eq!(filling.text("{cwd}/{root}"), "/p/{root}//p");
        assert_eq!(filling.text("{args} {nope} { {"), "{args} {nope} { {");
        assert_eq!(filling.text("{adapter-dir}/x"), "{adapter-dir}/x");
        assert_eq!(filling.text("${{port}}"), "${4711}");
    }

    #[test]
    fn the_program_is_the_first_file_of_the_command() {
        let dir = std::env::temp_dir().join(format!("flux-dap-filling-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.rb"), "").unwrap();
        let spec = |program: &str, args: &[&str]| RunSpec {
            program: program.into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            cwd: dir.clone(),
            env: Vec::new(),
            pre_launch: None,
        };
        let script = Filling::new(&dir, &spec("ruby", &["-w", "app.rb", "-p", "80"]));
        assert_eq!(script.program, dir.join("app.rb").to_string_lossy());
        assert_eq!(script.args, ["-p", "80"]);
        let native = Filling::new(&dir, &spec("./app.rb", &["-p", "80"]));
        assert_eq!(native.program, dir.join("./app.rb").to_string_lossy());
        assert_eq!(native.args, ["-p", "80"]);
        let neither = Filling::new(&dir, &spec("rails", &["server"]));
        assert_eq!((neither.program.as_str(), neither.args.len()), ("rails", 1));
        std::fs::remove_dir_all(&dir).ok();
    }
}
