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

1. Code lives in its domain folder under `flux-app/src/`: `editor/`,
   `media/`, `git/`, `agents/`, `plugins/`, `flows/`, and on top `workspace/`, `frame/`, `project/`,
   `search/`, `welcome/`, `app/`. A file doesn't repeat its folder's name (`git/log.rs`, not
   `git/git_log.rs`). Extracted domains live in `crates/flux-base/` for the shared UI and `crates/flux-terminal/` for terminal views.
2. Inside a domain or a crate, code lives in layers that its index (`terminal.rs`, a crate's
   `lib.rs`) declares inline: `api` (the contracts others use: types, events, traits), `actions.rs`
   (actions and key bindings), `model/` (state and logic, tested without a window), `ui/` (gpui
   views), `services/` (processes, disk, network, OS). A layer appears when it has code; an index
   holds only `mod` and `use`. The plugins' SDK (`flux-plugin-api`) stays as it is: its modules
   are the paths plugins are built against.
3. Types live apart from code. A topic with its own types is a folder: `structs/`, `enums/` and
   `traits/` hold one type per file, named after the type; `implementations/<type>.rs` holds all
   the code of that type (its `impl` blocks and trait impls), `implementations/<purpose>.rs` the
   functions without a type. A topic with only functions stays one file; tests stay next to their
   code; the actions with fields (`#[derive(Action)] struct`) live in the domain's `actions.rs`
   with the others. The reference is the terminal: `crates/flux-terminal/` and
   `crates/flux-term/`.
4. Dependencies go one way: base → terminal → editor (with media) → git → web → board → agents → plugins → flows →
   the top. A module uses its own folder and the ones before it. To reach the other way, put an
   action or a registry in `flux-base` with the handler in the owner, or emit an event the top
   subscribes to. Rules 2–4 are checked in CI (`tools/domain-check`): what predates them is listed
   in its baseline, which only shrinks.
5. No new `WeakEntity<Workspace>` outside `workspace.rs` and `workspace/`: a domain's glue with the
   window lives in `workspace/<zone>.rs`, and the domain gets data, a callback or its own entity.
6. New files stay under 1,000 lines, new functions under 100; the big ones that exist only shrink
   (`tools/size-ratchet`, checked in CI).
7. One responsibility per file and function. Logic without gpui (parsing, building rows, sorting)
   is separate from views and tested without a window.
8. No duplicates and no `utils`/`helpers`/`common` dumps: look in `flux-base` first; a helper two
   domains need goes to `flux-base`.
9. No abstractions for the future: a shared type or trait needs two or three real cases.
10. Minimal visibility: `pub(crate)` only for what other modules use; entity fields stay private
    (`pub(in <topic>)` when the type's code in `implementations/` needs them).
11. Moving code and changing behavior go in separate commits.
12. Before reporting done: `cargo fmt`, clippy with `-D warnings` with and without the `scenario`
    feature, on macOS and Windows (`scripts/check-windows.sh`), the tests, the size ratchet and the
    domain check.

## Conventions

Code, comments and docs in this repository are in English. The UI is localized (English, Russian):
user-visible strings go through `crate::i18n::tr`/`trf`/`trn`, with Russian translations in
`crates/flux-base/src/model/ru/implementations/`.

Development happens on the `pre-release` branch; `main` holds the released version and takes only
pull requests from `pre-release` and `hotfix/*` (`CONTRIBUTING.md`, `.github/rulesets/`).

Rust is installed via Homebrew rustup (keg-only): in a non-interactive shell run
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"` first. `ls` may be aliased to `eza`, which can
hang — use `/bin/ls`.
