# 0002: Tauri 2 with a Rust core

- Status: accepted
- Date: 2026-12-21

## Context and problem

Simargl must start fast, run on macOS, Windows and Linux, embed a code editor and document viewers,
and do heavy local work (indexing gigabytes of session history, querying large tables).

## Options considered

- **Tauri 2 (Rust core, system web view).** Small binaries, fast start, Rust for heavy work, web
  libraries (Monaco, pdf.js, xterm.js) for UI.
- **Electron.** Mature, but large memory and start-up cost, the weight Simargl exists to avoid.
- **Native Rust GUI (for example gpui, egui).** Fastest, but no ready code editor or document
  viewers; the mature option (gpui) ships with GPL code around it.
- **Extending an existing editor.** Inherits its weight or its license.

## Decision

Tauri 2. Heavy work lives in Rust crates under `crates/`; the UI is React + TypeScript.

## Consequences

- The UI depends on each OS's web view (WebKit, WebView2, WebKitGTK); UI tests run on all three in CI.
- Rust and Node.js are both required to build.
