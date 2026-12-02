# For agents

Project documentation lives in the Obsidian wiki `../flux-wiki` (`~/dev/personal/flux-dev/flux-wiki`),
written in Russian. Before working, read `Agent Guide.md`, `Roadmap.md` and the latest entries of
`Journal.md`; after working, update the journal, the roadmap and the affected arc42 sections as
`Agent Guide.md` describes. Any UI work follows the design system (`design/Design System.md`).

Before writing any code, read `Agent Development Guide.md` in the wiki: the code standards, the
localization rules, how to test (UI included) and the checklist a piece of work must pass before it
is reported done. It is mandatory for every agent. Report only what you ran in this session as
verified, with the numbers from the output.

Code, comments and docs in this repository are in English. The UI is localized (English, Russian):
user-visible strings go through `crate::i18n::tr`/`trf`/`trn`, with Russian translations in
`crates/flux-app/src/i18n/ru/`.

Development happens on the `pre-release` branch; `main` holds the released version and takes only
pull requests from `pre-release` and `hotfix/*` (`CONTRIBUTING.md`, `.github/rulesets/`).

Rust is installed via Homebrew rustup (keg-only): in a non-interactive shell run
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"` first. `ls` may be aliased to `eza`, which can
hang — use `/bin/ls`.
