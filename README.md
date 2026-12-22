# Peroun

Peroun is a fast desktop workbench for AI coding agents. It puts every agent session from every
repository in one window: search them, read their transcripts, resume them, and run several side
by side. Work documents (spreadsheets, PDFs, slides) open natively, and a built-in editor covers
day-to-day code changes. Claude Code is the first supported agent; others follow through one agent
interface.

Peroun takes its name from Perun, the Slavic god of thunder; "Peroun" is an old transliteration
of the name.

> **Status: pre-alpha, local only.** Nothing is released yet. See
> [the task board](docs/tasks/README.md) for progress.

## Platforms

macOS 14+, Windows 10+ and Linux (Ubuntu 22.04+ or equivalent), on x64 and arm64.

## Build from source

1. Install the prerequisites. `cargo xtask prereqs` lists anything missing, with the install
   command for your OS. You need Rust (via [rustup](https://rustup.rs)), Node.js 22+ and npm, and
   the [Tauri system dependencies](https://tauri.app/start/prerequisites/) for your OS.
2. Install the git hooks: `cargo xtask hooks`.
3. Install the JavaScript dependencies: `npm install`.
4. Run the full quality gate: `cargo xtask check`.
5. Start the app in development mode, from the repository root: `npm run dev`. It first builds
   the agent sidecar (`npm run --workspace sidecar build`) and the key helper
   (`cargo build -p peroun-secrets`), then starts the app. `cargo` must be on your `PATH` (with
   Homebrew's rustup, add `$HOME/.cargo/bin` and `$(brew --prefix rustup)/bin`). Chat sessions
   also need Node.js on your `PATH` and an installed Claude Code (`claude`), until a later release
   bundles Node.js.

## Documentation

| Read this | For |
| --- | --- |
| [docs/README.md](docs/README.md) | Map of all documentation |
| [docs/specs/2026-12-21-design.md](docs/specs/2026-12-21-design.md) | What Peroun is and why |
| [docs/architecture.md](docs/architecture.md) | How the parts fit together |
| [docs/tasks/README.md](docs/tasks/README.md) | Progress, one file per task |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to contribute |
| [AGENTS.md](AGENTS.md) | Rules for AI coding agents working on this repository |

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Claude is a trademark of Anthropic. Peroun is not affiliated with or endorsed by Anthropic or any
other AI provider.
