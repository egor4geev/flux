<div align="center">

<img src="docs/images/icon.png" width="112" alt="Flux">

# Flux

**A fast, native code editor for macOS and Windows — a complete Git workflow and coding agents, built in.**

![status](https://img.shields.io/badge/status-early%20development-8590ff)
![platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-a3abc3)
![license](https://img.shields.io/badge/license-MIT-4fd18b)

</div>

<p align="center">
  <img src="docs/images/hero.png" alt="Flux: the Claude console on the left — one session pinging localhost, one asking which color format to add with its options, one done — and a session\'s chat with Claude\'s edit to color.rs and the Done summary" width="100%">
</p>

## Features

### Fast and native

An app for macOS and Windows written in Rust and drawn by the GPU: Flux opens instantly, and typing, scrolling and
searching never wait, even in files with tens of thousands of lines. Popovers grow out of where you
called them, panels glide and buttons spring back — and nothing ever waits for an animation. Find a
file by a few letters of its name, search the whole project with a live preview, run any command
from the palette — the keyboard comes first and every action shows its keys, in English or Russian.

### Understands your code

Errors as you type, completion, go to definition, find usages and rename — from language servers Flux
installs by itself. <kbd>⌥</kbd><kbd>↵</kbd> on an error offers the quick fixes, and the scrollbar maps
the file's errors, warnings and changes. Languages inside languages are highlighted too: the script and
styles of an HTML page, Markdown's code blocks, every part of a Vue, Svelte, Astro or Angular
component — with Tailwind CSS and ESLint working next to the framework's own server.

### Git, all of it

A commit window with changelists and checkboxes down to single changes, a side-by-side diff you can
edit, every branch operation in one popup, a three-way merge tool, a log with a graph and an
interactive rebase, and who changed each line right in the gutter.

### Coding agents, built in

A native chat for your own **Claude Code** and **Google Gemini** CLIs with your existing accounts — no
API keys. Sessions from all connected agents live side by side as editor tabs; the **Agents** console
(<kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>) lists what each one is doing, lets you filter by agent, answer permission
prompts and questions without leaving your file, and keeps the project's history. Closing a tab doesn't
stop an agent. Every edit opens as a diff you accept or trim, and each session's changes gather in its
own changelist in the Commit window to review, roll back or commit. <kbd>⌥</kbd><kbd>↵</kbd> and the
editor menu ask your default agent to fix or explain code right where it is, or start in another agent.
The status bar shows the flag of the country your IP address is in: with per-agent country checks and
proxy settings, Flux stops blocked agents at once and sends nothing until the country changes.

### Plugins in a sandbox

Plugins run as WebAssembly: they can't crash Flux and reach only what you allowed when you installed
them. The Marketplace brings languages, color themes and file icons in one click — and integrations
such as [Yandex Tracker](https://github.com/egor4geev/flux-plugins/tree/main/plugins/flux.yandex),
[FluxGram](https://github.com/egor4geev/flux-plugins/tree/main/plugins/flux.fluxgram) — Telegram chats in the editor, with Claude at hand — and
[Flux Remote](https://github.com/egor4geev/flux-plugins/tree/main/plugins/flux.remote) — your Claude sessions from the phone, through your own Telegram bot.
Write your own in Rust: [Writing plugins](docs/plugins.md).

### A terminal built in

Your own shell with its prompt and colours, under the editor or as a tab next to your files
(<kbd>⌥</kbd><kbd>F12</kbd>). Split it, search its output, and ⌘-click a `file:line` from a compiler
or a test run to jump right there.

## Install

Download the `.dmg` from the [latest release](https://github.com/egor4geev/flux/releases/latest) —
`macos-aarch64` for Apple silicon, `macos-x86_64` for Intel — open it and drag Flux to Applications.
Flux needs macOS 12 or later.

Flux isn't notarized by Apple, so macOS blocks the first launch of a downloaded Flux, saying it can't
verify the app. Once:

1. Open Flux and close the message.
2. Open **System Settings → Privacy & Security**, find the note that Flux was blocked and click
   **Open Anyway**.
3. Confirm with your password or Touch ID.

Since macOS 15, Control-click → Open no longer gets past this. From then on Flux updates itself: it
tells you when a new version is out, and **Update and Restart** installs it without asking again.
Want the versions still being tried? **Settings → Updates → Channel: Beta**.

On Windows 10 (version 1903 or later) or 11, download `Flux-<version>-windows-x86_64-setup.exe`
(`windows-aarch64` for ARM processors) from the same page and run it: Flux installs for you alone,
without administrator rights, and adds itself to the Start menu — and, if you like, "Open with Flux"
to folders. The `.zip` next to it is Flux to run without installing. Flux isn't signed, so Windows
SmartScreen stops its first launch: click **More info → Run anyway** once. Updates install by
themselves, as on the Mac.

On its first launch Flux opens a short guide: the interface language, the theme and the look of the
window, the plugins of the languages you write in, coding agents (Claude Code and Google Gemini), and a
few slides on working in Flux — each with a live task. It is always at hand in **Help → Welcome Guide**.

## Build from source

You need [Rust](https://rustup.rs) with the WebAssembly target for the built-in plugins
(`rustup target add wasm32-wasip2`; without it Flux builds without them), [CMake](https://cmake.org)
(`brew install cmake`) and the Xcode Command Line Tools.

```sh
git clone https://github.com/egor4geev/flux.git
cd flux
scripts/bundle-macos.sh
open target/release/Flux.app
```

Flux for Windows can be built on a Mac too (`rustup target add x86_64-pc-windows-gnu`,
`brew install mingw-w64`): `scripts/bundle-windows.sh` makes
`dist/windows/Flux-<version>-windows-x86_64.zip`.

`main` follows the releases; development happens on `pre-release`. Open a folder with
<kbd>⌘</kbd><kbd>O</kbd> or pick a recent project on the start screen. For coding agents, install
[Claude Code](https://code.claude.com) or, for Google Gemini, the
[Antigravity CLI](https://antigravity.google/docs/cli/reference/) and sign in once.

## Feedback

- **Found a bug?** Help → Report a Bug… opens the form on GitHub with your version of Flux and your Mac
  already filled in — or [open an issue](https://github.com/egor4geev/flux/issues/new/choose) yourself.
- **An idea or a question?** Help → Suggest a Feature… and Ask a Question… take you to
  [Discussions](https://github.com/egor4geev/flux/discussions).
- **A problem with a plugin from the Marketplace?** The catalog's plugins have their own issues in
  [flux-plugins](https://github.com/egor4geev/flux-plugins/issues).
- **A security issue?** Please report it privately, as [SECURITY.md](SECURITY.md) explains.

## Contributing

Pull requests are welcome — read [CONTRIBUTING.md](CONTRIBUTING.md) first. They go to the
`pre-release` branch, not `main`.

## License

[MIT](LICENSE)
