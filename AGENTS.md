# For agents

Project documentation lives in the Obsidian wiki `../flux-wiki` (`~/dev/personal/flux-dev/flux-wiki`),
written in Russian. Before working, read `Agent Guide.md`, `Roadmap.md` and the latest entries of
`Journal.md`; after working, update the journal, the roadmap and the affected arc42 sections as
`Agent Guide.md` describes. Any UI work follows the design system (`design/Design System.md`).

Before writing any code, read `Agent Development Guide.md` in the wiki: the code standards, the
localization rules, how to test (UI included) and the checklist a piece of work must pass before it
is reported done. It is mandatory for every agent. Report only what you ran in this session as
verified, with the numbers from the output.

## Hard rules for code

The full list with the reasons is in `Agent Development Guide.md` → «Жёсткие правила». Work that
breaks one of them is not done, however well it runs.

1. Code lives in its domain folder under `crates/flux-app/src/`: `base/`, `terminal/`, `editor/`,
   `media/`, `git/`, `agents/`, `plugins/`, `flows/`, and on top `workspace/`, `frame/`, `project/`,
   `search/`, `welcome/`, `app/`. A file doesn't repeat its folder's name (`git/log.rs`, not
   `git/git_log.rs`). Each folder becomes a crate.
2. Dependencies go one way: base → terminal → editor (with media) → git → agents → plugins → flows →
   the top. A module uses its own folder and the ones before it. To reach the other way, put an
   action or a registry in `base/` with the handler in the owner, or emit an event the top
   subscribes to.
3. No new `WeakEntity<Workspace>` outside `workspace.rs` and `workspace/`: a domain's glue with the
   window lives in `workspace/<zone>.rs`, and the domain gets data, a callback or its own entity.
4. New files stay under 1,000 lines, new functions under 100; the big ones that exist only shrink
   (`tools/size-ratchet`, checked in CI).
5. One responsibility per file and function. Logic without gpui (parsing, building rows, sorting)
   is separate from views and tested without a window.
6. No duplicates and no `utils`/`helpers`/`common` dumps: look in `base/` first; a helper two
   domains need goes to `base/`.
7. No abstractions for the future: a shared type or trait needs two or three real cases.
8. Minimal visibility: `pub(crate)` only for what other modules use; entity fields stay private.
9. Moving code and changing behavior go in separate commits.
10. Before reporting done: `cargo fmt`, clippy with `-D warnings` with and without the `scenario`
    feature, on macOS and Windows (`scripts/check-windows.sh`), the tests, the size ratchet.

## Conventions

Code, comments and docs in this repository are in English. The UI is localized (English, Russian):
user-visible strings go through `crate::i18n::tr`/`trf`/`trn`, with Russian translations in
`crates/flux-app/src/i18n/ru/`.

Development happens on the `pre-release` branch; `main` holds the released version and takes only
pull requests from `pre-release` and `hotfix/*` (`CONTRIBUTING.md`, `.github/rulesets/`).

Rust is installed via Homebrew rustup (keg-only): in a non-interactive shell run
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"` first. `ls` may be aliased to `eza`, which can
hang — use `/bin/ls`.
