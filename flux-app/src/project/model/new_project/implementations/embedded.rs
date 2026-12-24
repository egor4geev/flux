//! `templates/projects/` built into Flux. The tests compare the list with the folder.

/// A file of a preset's folder.
macro_rules! of {
    ($path:literal) => {
        include_str!(concat!("../../../../../../templates/projects/", $path))
    };
}

/// A file of `templates/plugin/`.
macro_rules! plugin {
    ($path:literal) => {
        (
            $path,
            include_str!(concat!("../../../../../../templates/plugin/", $path)),
        )
    };
}

/// The manifest of each preset, and its files: the path in the project, the text.
type Embedded = (&'static str, &'static [(&'static str, &'static str)]);

pub(in crate::project::model::new_project) const EMBEDDED: &[Embedded] = &[
    (of!("blank/preset.toml"), &[]),
    (
        of!("react-ts/preset.toml"),
        &[
            ("src/App.tsx", of!("react-ts/src/App.tsx")),
            ("src/main.tsx", of!("react-ts/src/main.tsx")),
            ("src/style.css", of!("react-ts/src/style.css")),
            (".gitignore", of!("react-ts/gitignore")),
            ("index.html", of!("react-ts/index.html")),
            ("package.json", of!("react-ts/package.json")),
            ("tsconfig.json", of!("react-ts/tsconfig.json")),
            ("vite.config.ts", of!("react-ts/vite.config.ts")),
        ],
    ),
    (
        of!("vue-ts/preset.toml"),
        &[
            ("src/App.vue", of!("vue-ts/src/App.vue")),
            ("src/main.ts", of!("vue-ts/src/main.ts")),
            ("src/style.css", of!("vue-ts/src/style.css")),
            (".gitignore", of!("vue-ts/gitignore")),
            ("index.html", of!("vue-ts/index.html")),
            ("package.json", of!("vue-ts/package.json")),
            ("tsconfig.json", of!("vue-ts/tsconfig.json")),
            ("vite.config.ts", of!("vue-ts/vite.config.ts")),
        ],
    ),
    (
        of!("static-site/preset.toml"),
        &[
            ("index.html", of!("static-site/index.html")),
            ("main.js", of!("static-site/main.js")),
            ("style.css", of!("static-site/style.css")),
        ],
    ),
    (
        of!("python-fastapi/preset.toml"),
        &[
            ("app/__init__.py", of!("python-fastapi/app/__init__.py")),
            ("app/main.py", of!("python-fastapi/app/main.py")),
            (
                "tests/test_health.py",
                of!("python-fastapi/tests/test_health.py"),
            ),
            (".gitignore", of!("python-fastapi/gitignore")),
            ("requirements.txt", of!("python-fastapi/requirements.txt")),
        ],
    ),
    (
        of!("go-http/preset.toml"),
        &[
            (".gitignore", of!("go-http/gitignore")),
            ("go.mod", of!("go-http/go.mod")),
            ("main.go", of!("go-http/main.go")),
            ("main_test.go", of!("go-http/main_test.go")),
        ],
    ),
    (
        of!("rust-cli/preset.toml"),
        &[
            ("src/main.rs", of!("rust-cli/src/main.rs")),
            (".gitignore", of!("rust-cli/gitignore")),
            ("Cargo.toml", of!("rust-cli/Cargo.toml")),
        ],
    ),
    (
        of!("rust-lib/preset.toml"),
        &[
            ("src/lib.rs", of!("rust-lib/src/lib.rs")),
            (".gitignore", of!("rust-lib/gitignore")),
            ("Cargo.toml", of!("rust-lib/Cargo.toml")),
        ],
    ),
    (
        of!("flux-plugin/preset.toml"),
        &[
            plugin!("icons/hello.svg"),
            plugin!("locales/ru.toml"),
            plugin!("src/lib.rs"),
            (".gitignore", of!("flux-plugin/gitignore")),
            plugin!("Cargo.toml"),
            plugin!("flux-plugin.toml"),
        ],
    ),
];
