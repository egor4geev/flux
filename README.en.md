<div align="center">

<img src="docs/images/icon.png" width="88" alt="Flux">

# Flux

**A code editor where multiple AI agents work alongside you.**

While you build a feature, Claude investigates a failing test and Gemini reviews the latest commit.

**[Download for macOS and Windows](https://github.com/egor4geev/flux/releases/latest)** · [Installation](#installation) · [Русский](README.md)

[![Latest release](https://img.shields.io/github/v/release/egor4geev/flux?label=release&color=8590ff)](https://github.com/egor4geev/flux/releases/latest)
[![MIT license](https://img.shields.io/badge/MIT-4fd18b)](LICENSE)

</div>

![The Agents console tracks four tasks on the left. Claude’s code changes and the rollback button are on the right.](docs/images/hero.png)

## Close the tab. Your agent keeps working.

The **Agents console** shows who's working, who's done and who needs an answer. You can reply and check each agent's remaining quota right there.

Flux groups changes by session. Open Claude's edits, compare them with your code and pick the lines you want to commit. Run the tests in the built-in terminal.

**Try it on your own project.** Connect Claude, Gemini or ChatGPT in **Settings → Agents**, open a project and send this in the chat.

> Review the latest commit. What could it break? Find the tests that cover those cases and tell me what's missing. Don't change anything yet.

**ChatGPT** works through the Codex CLI: give it tasks and generate images right in the chat. New features come to the **Beta** channel first. You can choose it in **Settings → Updates**.

## Track down a bug together

A test fails and you can't see why. Send this in the chat.

> The discount test fails. Stop where the discount is calculated, look at the values and tell me what's wrong. Don't change anything yet.

The agent runs the test under a debugger, gets to the right line and reads the variables. Before the first run, Flux shows you the command and asks. The agent console shows where the program stands. Click **Take Over** and keep stepping yourself.

It takes a couple of clicks without an agent, too. ▶ beside a test runs it, and the bug in the title bar starts the debugger. Flux finds your project's commands, builds the program and gets the debugger itself. This works for JavaScript, TypeScript, Python, Rust, Go, C and C++, and you can add [other languages](docs/debugging.md).

## Open a board next to your chat

> Show three tasks on a board with checkboxes and an “Incomplete only” button. Use sample tasks.

Click **Mark up**, pick a spot on the board and write a comment. You can mark several places and send all the comments in one message. Bookmark the board, and it opens without the chat, in this project or in all of them.

**Review a local site.** Start your server, choose **Open local site…** in the board menu and enter a port, for example `localhost:5173`. Click **Mark up** and pick an element. The agent gets a screenshot, the styles and an HTML excerpt with your note, so check the page for private data first. Signing in, submitting forms and hot reload don't work in the preview yet.

## Describe a routine. Flux turns it into a workflow.

> When someone mentions me on Telegram, draft a short reply. Show it to me before sending.

Your agent asks follow-up questions and builds the workflow on a canvas. You can change any step and test the whole workflow without sending a message.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/flows-dark-en.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/flows-light-en.png">
    <img src="docs/images/flows-dark-en.png" alt="A Flux workflow that turns a Telegram mention into a draft, waits for approval and sends the reply" width="100%">
  </picture>
</p>

Connect **FluxGram** for Telegram and **Flux Remote** to edit and approve replies from your phone. You can also use your own Telegram bot to pick up a conversation with an agent where you left off in the editor.

The same idea works for code. When someone assigns you an issue in **Yandex Tracker**, an agent can investigate, prepare a fix in a separate copy of the project and run the tests. You can keep working on your own branch.

Find these plugins, languages and themes in the [Flux catalog](https://github.com/egor4geev/flux-plugins), or [build a plugin](docs/plugins.md) for your own service.

## Installation

[Download the latest release](https://github.com/egor4geev/flux/releases/latest). On first launch, Flux helps you choose a language and theme and connect your agents. Updates are automatic.

<details>
<summary><strong>macOS 12 or later</strong> · Apple silicon and Intel</summary>

Download the `.dmg` marked `macos-aarch64` for Apple silicon or `macos-x86_64` for Intel. Drag Flux to Applications.

If macOS shows a warning when you first open a build from the official release, dismiss it. Go to **System Settings → Privacy & Security**, click **Open Anyway** and confirm with your password or Touch ID.

</details>

<details>
<summary><strong>Windows 10 and 11</strong> · x64 and ARM64</summary>

Choose the installer ending in `windows-x86_64-setup.exe` for most PCs or `windows-aarch64-setup.exe` for ARM. You don't need administrator rights. A portable `.zip` is also available.

If SmartScreen shows a warning, check that you downloaded the installer from the official Flux release and choose **More info → Run anyway**.

</details>

<details>
<summary>Build from source</summary>

To build on macOS, install [Rust](https://rustup.rs), [CMake](https://cmake.org) and the Xcode Command Line Tools.

```sh
git clone https://github.com/egor4geev/flux.git
cd flux
rustup target add wasm32-wasip2
scripts/bundle-macos.sh
open target/release/Flux.app
```

To build for Windows on a Mac, run `rustup target add x86_64-pc-windows-gnu`, `brew install mingw-w64` and `scripts/bundle-windows.sh`.

</details>

## What would you hand off to Flux?

[Tell us about a task](https://github.com/egor4geev/flux/discussions) you find yourself doing every day. If Flux already saves you time, a star on GitHub helps other developers find it.

[Report a bug](https://github.com/egor4geev/flux/issues/new/choose) · [Contribute](CONTRIBUTING.md) · [Report a vulnerability](SECURITY.md) · [MIT](LICENSE)
