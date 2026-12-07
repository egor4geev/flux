# Rulesets

The branch rules of this repository, as GitHub's ruleset JSON — `scripts/github-setup.sh` creates or
updates them by name (they can also be imported by hand: Settings → Rules → Rulesets → New ruleset →
Import a ruleset).

- `main.json` — the released version: no deletion, no force pushes, changes only through a pull
  request, merged with a merge commit (a release keeps the commits of `pre-release`, so the two
  branches' histories don't drift apart), and the required check `PR source`
  (`.github/workflows/pr-source.yml`): pull requests come only from `pre-release` or `hotfix/*`; and
  the CI checks `Format` and `Clippy and tests (macOS)` (`.github/workflows/ci.yml`, part 10.8). No
  one bypasses them. `integration_id` 15368 is GitHub Actions: no one else can report those checks.
- `pre-release.json` — development: no deletion, no force pushes; direct pushes are fine.

Repository Actions policies live alongside these in `.github/actions-policies/*.json` and are
synced by `scripts/github-setup.sh` too:

- `../actions-policies/pr-source.json` — allows `pull_request_target` specifically for
  `.github/workflows/pr-source.yml` (GitHub blocks `pull_request_target` on public repositories by
  default unless a repository Actions policy permits it).
