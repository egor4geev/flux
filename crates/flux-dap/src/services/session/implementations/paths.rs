use super::super::Paths;
use crate::{Place, StackFrame};
use flux_platform::path_style::{canonicalize, simplified};
use std::path::{Path, PathBuf};

impl Paths {
    pub(in crate::services::session) fn new(root: &Path) -> Self {
        let root = simplified(root.to_owned());
        Self {
            real: canonicalize(&root).unwrap_or_else(|_| root.clone()),
            root,
            ..Self::default()
        }
    }

    pub(in crate::services::session) fn outgoing(&mut self, path: &Path) -> PathBuf {
        if let Some(value) = self.outgoing.get(path) {
            return value.clone();
        }
        let real = canonicalize(path).unwrap_or_else(|_| {
            path.strip_prefix(&self.root)
                .map_or_else(|_| simplified(path.to_owned()), |rel| self.real.join(rel))
        });
        self.outgoing.insert(path.to_owned(), real.clone());
        let visible = if path.starts_with(&self.root) {
            simplified(path.to_owned())
        } else {
            self.displayed(&real, path)
        };
        self.outgoing.insert(visible.clone(), real.clone());
        self.incoming.insert(real.clone(), visible);
        real
    }
    pub(in crate::services::session) fn translate(&mut self, location: &mut Place) {
        let path = simplified(std::mem::take(&mut location.path));
        if let Some(value) = self.incoming.get(&path) {
            location.path = value.clone();
            return;
        }
        let real = self.outgoing(&path);
        let displayed = self.displayed(&real, &path);
        self.incoming.insert(path, displayed.clone());
        self.incoming.insert(real.clone(), displayed.clone());
        self.outgoing.insert(displayed.clone(), real);
        location.path = displayed;
    }
    fn displayed(&self, real: &Path, path: &Path) -> PathBuf {
        real.ancestors()
            .find(|ancestor| flux_platform::same_path(ancestor, &self.real))
            .and_then(|base| real.strip_prefix(base).ok())
            .map(|relative| self.root.join(relative))
            .unwrap_or_else(|| path.to_owned())
    }
    fn in_go_module(&mut self, path: &Path) -> bool {
        for parent in path.ancestors().skip(1) {
            if *self
                .modules
                .entry(parent.to_owned())
                .or_insert_with(|| parent.join("go.mod").is_file())
            {
                return true;
            }
            if parent.ends_with("go") {
                break;
            }
        }
        false
    }
    pub(in crate::services::session) fn frame(&mut self, frame: &mut StackFrame) {
        if let Some(location) = &mut frame.place {
            self.translate(location);
            let path = location
                .path
                .to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase();
            let outside = !location.path.starts_with(&self.root);
            frame.library |= outside && path.contains("/pkg/mod/")
                || outside && path.contains("/go/src/") && !self.in_go_module(&location.path)
                || outside
                    && [
                        "/libexec/src/",
                        "/lib/rustlib/",
                        "/lib/python",
                        "/lib/node/",
                        "/library/developer/",
                        "/opt/homebrew/cellar/",
                    ]
                    .iter()
                    .any(|dir| path.contains(dir));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrameId;
    use serde_json::json;

    #[test]
    fn go_toolchains_and_project_sources() {
        let base = std::env::temp_dir();
        let mut paths = Paths::new(&base.join("project"));
        for (name, expected) in [
            ("go/src/sort/slice.go", true),
            ("tools/libexec/src/sort/slice.go", true),
            ("go/pkg/mod/math/file.go", true),
            ("project/pkg/mod/math/file.go", false),
            ("project/go/src/foo.go", false),
            ("nearby/main.go", false),
        ] {
            let item = json!({"source":{"path":base.join(name)},"line":5});
            let mut frame = crate::services::wire::frame(&item, FrameId(2));
            paths.frame(&mut frame);
            assert_eq!(frame.library, expected)
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_project_and_real_paths_round_trip() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        let alias = std::env::temp_dir().join(format!("flux-dap-link-{}", std::process::id()));
        std::os::unix::fs::symlink(project, &alias).unwrap();
        let mut paths = Paths::new(&alias);
        let actual = canonicalize(&project.join("Cargo.toml")).unwrap();
        assert_eq!(paths.outgoing(&alias.join("Cargo.toml")), actual);
        std::fs::remove_file(&alias).unwrap();
        let mut place = Place {
            path: actual,
            line: 6,
            column: 3,
        };
        paths.translate(&mut place);
        assert_eq!(place.path, alias.join("Cargo.toml"));
        place.path = canonicalize(&project.join("src/lib.rs")).unwrap();
        paths.translate(&mut place);
        assert_eq!(place.path, alias.join("src/lib.rs"));
    }
}
