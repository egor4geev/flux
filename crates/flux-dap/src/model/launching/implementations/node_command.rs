//! Whether a command of JavaScript starts a development server, and of which package: then the code
//! to debug is in the browser too.

use std::path::{Path, PathBuf};

use crate::model::launching::{Packages, node_script, program_name};

/// `npm run dev` runs a script that may run another one.
const MAX_SCRIPTS: usize = 5;

/// Keys that name the folder a package manager works in.
const FOLDERS: &[&str] = &["--prefix", "-C", "--dir", "--cwd"];

/// Keys that name a package of the workspace.
const MEMBERS: &[&str] = &["-w", "--workspace", "--filter", "-F"];

/// Every package of the workspace that has the script.
const ALL_MEMBERS: &[&str] = &["-ws", "--workspaces", "-r", "--recursive"];

/// The folder of the package `program args` runs a script of, and whether that is a development
/// server. `folder` — where the command runs.
pub(crate) fn served_package(
    program: &str,
    args: &[String],
    folder: &Path,
    packages: &Packages,
) -> (PathBuf, bool) {
    let words: Vec<String> = std::iter::once(program_name(program).to_string())
        .chain(args.iter().cloned())
        .collect();
    match serves(&words, folder, packages, 0) {
        Some(served) => (served, true),
        None => {
            let own = targets(&words, folder, packages).into_iter().next();
            (
                own.map_or_else(|| folder.to_path_buf(), |(folder, _)| folder),
                false,
            )
        }
    }
}

/// The packages a command of a package manager is for, and the words left without their keys. A
/// command of something else is for the package it runs in.
fn targets(words: &[String], folder: &Path, packages: &Packages) -> Vec<(PathBuf, Vec<String>)> {
    let nearest = |folder: &Path| {
        let mut all = folder.ancestors();
        let found = all.find(|folder| (packages.read)(folder).is_some());
        found.unwrap_or(folder).to_path_buf()
    };
    let Some((name, args)) = words.split_first() else {
        return Vec::new();
    };
    if !["npm", "pnpm", "yarn"].contains(&program_name(name)) {
        return vec![(nearest(folder), words.to_vec())];
    }
    let mut folder = folder.to_path_buf();
    let mut members: Vec<String> = Vec::new();
    let mut every = false;
    let mut rest = vec![name.clone()];
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        at += 1;
        // The arguments of the script. pnpm and yarn give it whatever comes after its name.
        let own = name == "npm" || rest[1..].iter().all(|word| word.starts_with('-'));
        if arg == "--" || !own {
            rest.extend_from_slice(&args[at - 1..]);
            break;
        }
        let (key, inline) = match arg.split_once('=') {
            Some((key, value)) => (key, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        // For pnpm `-w` is the root of the workspace, and has no value.
        let member = MEMBERS.contains(&key) && !(key == "-w" && name != "npm");
        if FOLDERS.contains(&key) || member {
            let value = inline.or_else(|| {
                at += 1;
                args.get(at - 1).cloned()
            });
            match value {
                Some(value) if member => members.push(value),
                Some(value) => folder.push(value),
                None => {}
            }
        } else if name == "yarn" && arg == "workspace" && args.get(at).is_some() {
            members.push(args[at].clone());
            at += 1;
        } else if name == "yarn" && arg == "workspaces" {
            // `yarn workspaces foreach -A run dev`.
            every = true;
            let run = args[at..].iter().position(|arg| arg == "run");
            at += run.unwrap_or(0);
        } else if arg == "-w" {
            folder = (packages.root)(&folder);
        } else if ALL_MEMBERS.contains(&arg.as_str()) {
            every = true;
        } else {
            rest.push(arg.clone());
        }
    }
    let own = nearest(&folder);
    if members.is_empty() && !every {
        return vec![(own, rest)];
    }
    let root = (packages.root)(&folder);
    let all = (packages.members)(&root);
    let meant = |member: &PathBuf| {
        every
            || members
                .iter()
                .any(|name| is_named(member, name, &root, packages))
    };
    let meant = all.into_iter().filter(meant);
    meant.map(|member| (member, rest.clone())).collect()
}

/// `web`, `@app/web`, `./packages/web`, and pnpm's `{packages/web}`, `@app/*`, `web...`.
fn is_named(member: &Path, name: &str, root: &Path, packages: &Packages) -> bool {
    let name = name.trim_matches(['.', '^']).trim_start_matches('/');
    let name = name.trim_matches(['{', '}', '/']);
    let called = (packages.read)(member);
    let called = called.as_ref().and_then(|package| package["name"].as_str());
    member == root.join(name)
        || called.is_some_and(|called| match name.split_once('*') {
            Some((start, end)) => {
                called.len() >= start.len() + end.len()
                    && called.starts_with(start)
                    && called.ends_with(end)
            }
            None => called == name || called.rsplit('/').next() == Some(name),
        })
}

/// The package whose development server `words` start.
fn serves(words: &[String], folder: &Path, packages: &Packages, depth: usize) -> Option<PathBuf> {
    let name = program_name(words.first()?);
    if !["npm", "pnpm", "yarn", "bun"].contains(&name) {
        return is_server(words, folder, packages, depth);
    }
    let targets = targets(words, folder, packages);
    targets.iter().find_map(|(folder, words)| {
        let args = &words[1..];
        let at = node_script(args)?;
        let word = |at: usize| args.get(at).map(String::as_str);
        let (script, inside) = match args[at].as_str() {
            "run" | "run-script" => (word(at + 1), &args[at..]),
            "exec" | "x" | "dlx" => (None, &args[at + 1..]),
            script => (Some(script), &args[at..]),
        };
        let package = (packages.read)(folder).unwrap_or_default();
        let text = script.and_then(|script| package["scripts"][script].as_str());
        match text {
            Some(text) if depth < MAX_SCRIPTS => script_serves(text, folder, packages, depth + 1),
            Some(_) => None,
            None => {
                let inside = inside.iter().skip_while(|arg| arg.starts_with('-'));
                let inside: Vec<String> = inside.cloned().collect();
                is_server(&inside, folder, packages, MAX_SCRIPTS)
            }
        }
    })
}

/// The same for a program that isn't a package manager.
fn is_server(
    words: &[String],
    folder: &Path,
    packages: &Packages,
    depth: usize,
) -> Option<PathBuf> {
    let (name, args) = words.split_first()?;
    let command = args.iter().find(|arg| !arg.starts_with('-'));
    let command = command.map(String::as_str);
    let is_one = match program_name(name) {
        // What stands before another command.
        "npx" | "cross-env" | "env" | "dotenv" | "nice" => {
            let inside = args
                .iter()
                .skip_while(|arg| arg.starts_with('-') || arg.contains('='));
            let inside: Vec<String> = inside.cloned().collect();
            return serves(&inside, folder, packages, depth);
        }
        "vite" => !matches!(command, Some("build" | "optimize" | "preview")),
        "astro" | "nuxt" | "nuxi" | "next" | "rsbuild" => {
            command.is_none_or(|command| command == "dev")
        }
        "ng" => matches!(command, Some("serve" | "s" | "dev")),
        "vue-cli-service" | "webpack" => command == Some("serve"),
        "react-scripts" => command == Some("start"),
        "svelte-kit" => command == Some("dev"),
        "webpack-dev-server" => true,
        "parcel" => !matches!(command, Some("build" | "watch" | "help")),
        _ => false,
    };
    let mut own = targets(words, folder, packages).into_iter();
    is_one
        .then(|| own.next().map(|(folder, _)| folder))
        .flatten()
}

/// A script is a line of the shell: one of its commands is enough.
fn script_serves(text: &str, folder: &Path, packages: &Packages, depth: usize) -> Option<PathBuf> {
    let mut folder = folder.to_path_buf();
    text.split(['&', '|', ';', '\n']).find_map(|command| {
        let words: Vec<String> = command
            .split_whitespace()
            .map(|word| word.trim_matches(['"', '\'']).to_string())
            // `NODE_ENV=development vite`.
            .skip_while(|word| word.contains('='))
            .collect();
        if let [cd, into] = words.as_slice()
            && cd == "cd"
        {
            folder.push(into);
            return None;
        }
        serves(&words, &folder, packages, depth)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_page_is_served_by_a_development_server_only() {
        let package = json!({ "scripts": {
            "dev": "vite",
            "start": "npm run dev -- --host",
            "both": "concurrently \"npm run api\" & NODE_ENV=dev npx vite --port 80",
            "api": "node server.js",
            "build": "vite build",
            "preview": "vite preview",
            "test": "vitest",
            "loop": "npm run loop",
            "ng": "ng",
            "app": "ng serve --open",
            "astro": "astro dev",
            "types": "vue-tsc && vite build",
        }});
        for (command, page) in [
            ("npm run dev", true),
            ("npm start", true),
            ("pnpm dev", true),
            ("yarn run dev --port 1", true),
            ("npm run both", true),
            ("npm run api", false),
            ("npm run build", false),
            ("npm run preview", false),
            ("npm test", false),
            ("npm run loop", false),
            ("npm run ng", false),
            ("npm run app", true),
            ("npm run astro", true),
            ("npm run types", false),
            ("npm run nothing", false),
            ("npx vite", true),
            ("npm exec -- vite", true),
            ("node_modules/.bin/vite --port 80", true),
            ("npx next dev", true),
            ("npx next start", false),
            ("node server.js", false),
            ("npx vitest", false),
            ("react-scripts start", true),
            ("webpack serve", true),
            ("webpack", false),
        ] {
            let (program, args) = flux_run::split_command_line(command).unwrap();
            let packages = Packages {
                read: &|folder| (folder == Path::new("/p")).then(|| package.clone()),
                root: &|folder| folder.to_path_buf(),
                members: &|_| Vec::new(),
            };
            let served = served_package(&program, &args, Path::new("/p/src"), &packages);
            assert_eq!(served, ("/p".into(), page), "{command}");
        }
    }

    #[test]
    fn a_package_of_a_workspace_serves_its_own_page() {
        let read = |folder: &Path| match folder.to_str()?.replace('\\', "/").as_str() {
            "/p" => Some(json!({ "scripts": {
                "dev": "npm run dev -w web",
                "site": "cd packages/web && vite",
                "api": "npm run dev --workspace=@app/api",
            }})),
            "/p/packages/web" => Some(json!({ "name": "@app/web", "scripts": { "dev": "vite" } })),
            "/p/packages/api" => {
                Some(json!({ "name": "@app/api", "scripts": { "dev": "node server.js" } }))
            }
            _ => None,
        };
        let packages = Packages {
            read: &read,
            root: &|_| "/p".into(),
            members: &|_| vec!["/p/packages/api".into(), "/p/packages/web".into()],
        };
        let (web, api) = ("/p/packages/web", "/p/packages/api");
        for (command, folder, page) in [
            ("npm run dev -w web", web, true),
            ("npm run dev -w packages/web -- --port 1", web, true),
            ("npm --workspace=@app/web run dev", web, true),
            ("npm run dev -w api", api, false),
            ("npm run dev -ws", web, true),
            ("npm run dev", web, true),
            ("npm run site", web, true),
            ("npm run api", "/p", false),
            ("npm --prefix packages/web run dev", web, true),
            ("pnpm --filter @app/web dev", web, true),
            ("pnpm -F ./packages/web... run dev", web, true),
            ("pnpm --filter=@app/a* dev", api, false),
            ("pnpm -r dev", web, true),
            ("pnpm -w dev", web, true),
            ("yarn workspaces foreach -A run dev", web, true),
            ("pnpm -C packages/web dev -w x", web, true),
            ("yarn workspace @app/web dev", web, true),
            ("yarn workspace @app/api run dev", api, false),
            ("yarn --cwd packages/web dev", web, true),
        ] {
            let (program, args) = flux_run::split_command_line(command).unwrap();
            let served = served_package(&program, &args, Path::new("/p"), &packages);
            assert_eq!(served, (folder.into(), page), "{command}");
        }
    }
}
