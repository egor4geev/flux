<div align="center">

<img src="docs/images/icon.png" width="112" alt="Flux">

# Flux

**A fast code editor with built-in AI agents and visual automations.**

[Русский](README.md) · **English**

[![release](https://img.shields.io/github/v/release/egor4geev/flux?label=release&color=8590ff)](https://github.com/egor4geev/flux/releases/latest)
![platform](https://img.shields.io/badge/macOS%20%7C%20Windows-a3abc3)
![license](https://img.shields.io/badge/MIT-4fd18b)

</div>

<p align="center">
  <img src="docs/images/hero.png" alt="Flux — a code editor with built-in AI agents, quota control and Git" width="100%">
</p>

## Why Flux

Flux opens instantly, stays fast on large projects and brings code, Git, the terminal, AI agents and background automations together in one clean window — no lengthy setup, no clutter of tabs.

### Agents work beside you — under your full control

Connect **Claude**, **Gemini** or **ChatGPT** in Settings → Agents. ChatGPT uses Codex CLI. Sign in with your ChatGPT account or use an API key. Open images from the chat in a tab and save a copy.

- **Several tasks at once.** Put one agent on a refactoring and another on a bug or a review. The single console (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>) shows who is doing what and who is waiting for your answer. Closing a tab doesn't stop the work.
- **Edits you can see.** Every code change shows up as a diff right away — accept it whole or roll back what you don't want. Each session's files gather in a changelist of their own for the commit, apart from your own edits.
- **Limits, proxies and a country check.** The bottom of the window always shows what is left of your quotas and the flag of your IP's country. Each agent gets its own proxy and list of allowed countries — if the route changes, Flux stops the requests at once to protect your account.

### Visual automations

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/flows-dark-en.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/flows-light-en.png">
    <img src="docs/images/flows-dark-en.png" alt="The Flux automations canvas: the Telegram Responder workflow during a run" width="100%">
  </picture>
</p>

Turn routine into a clear workflow (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>2</kbd>) — build it from blocks, or just describe the job in your own words and the agent builds the workflow for you. The stages of a workflow sit in coloured groups (<kbd>⌘</kbd><kbd>G</kbd>).

- **Background work that stays out of your way.** Automations can pick up tasks on their own, change code in an isolated branch, run the tests and send a short report while you work on another branch.
- **Limits spent wisely.** Flux keeps the share of your quota you set aside for manual work, switches between agents when a limit runs low or the country check pauses one, and queues events neatly — and runs a queued one right away when you ask.
- **Nothing goes out without your OK.** When a workflow reads a message or a task from another person, it can't answer outside without your confirmation — the draft comes to Pulse and to your phone, where you can edit or cancel it. **Stop All** works instantly.

### Everything for code, already inside

Code intelligence brings in the language tools it needs, no configs to write. Built-in **Git** covers the whole cycle — from committing single lines, diffs and merging conflicts to the history graph and interactive rebase. The terminal lives right in the window. The interface is fully in English and Russian (every shortcut works in both layouts), with the dark **Flux Night** and the light **Flux Day**, the **Islands** style or a strict **Flat** one, and scaling from 80 to 200 %.

### Plugin catalog

Add new abilities in one click — plugins run isolated and can't break the editor. The catalog already has languages, themes, icons and ready integrations for work: messengers, task trackers and remote control of sessions and approvals from your phone. Want to connect your own service? [Write a plugin](docs/plugins.md).

---

## Install

### macOS (12 or later)

Download the `.dmg` from the [latest release](https://github.com/egor4geev/flux/releases/latest) (`macos-aarch64` for Apple silicon, `macos-x86_64` for Intel) and drag Flux to Applications.

On the first launch macOS asks you to confirm the app (Flux isn't notarized by Apple) — once:

1. Open Flux and close the message.
2. Open **System Settings → Privacy & Security** and click **Open Anyway**.
3. Confirm with your password or Touch ID.

From then on Flux updates itself. To try new features before the release — **Settings → Updates → Channel: Beta**.

### Windows (10 and 11)

Download the installer `Flux-<version>-windows-x86_64-setup.exe` (`windows-aarch64` for ARM) from the [latest release](https://github.com/egor4geev/flux/releases/latest) — no administrator rights needed (a portable `.zip` sits next to it). On the first launch, click **More info → Run anyway** in SmartScreen. Updates then arrive by themselves.

On its first launch Flux walks you through a short guide: pick the theme and the language, connect your agents and find your way around. It is always at hand in **Help → Welcome Guide**.

---

## Build from source

<details>
<summary>For developers who want to build Flux locally</summary>

You need [Rust](https://rustup.rs) (`rustup target add wasm32-wasip2` for the built-in plugins), [CMake](https://cmake.org) and the Xcode Command Line Tools (on macOS).

```sh
git clone https://github.com/egor4geev/flux.git
cd flux
scripts/bundle-macos.sh
open target/release/Flux.app
```

Building for Windows on a Mac (`rustup target add x86_64-pc-windows-gnu`, `brew install mingw-w64`): `scripts/bundle-windows.sh`. `main` follows the releases; development happens on `pre-release`.

</details>

## Feedback

- **A bug** — **Help → Report a Bug…** or [Issues](https://github.com/egor4geev/flux/issues/new/choose).
- **An idea or a question** — **Help → Suggest a Feature…** and **Ask a Question…** or [Discussions](https://github.com/egor4geev/flux/discussions).
- **Plugins from the catalog** — [flux-plugins](https://github.com/egor4geev/flux-plugins).
- **A vulnerability** — [SECURITY.md](SECURITY.md) · **Contributing** — [CONTRIBUTING.md](CONTRIBUTING.md) · **License** — [MIT](LICENSE).
