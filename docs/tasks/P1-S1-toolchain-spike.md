---
id: P1-S1
title: "Toolchain spike"
plan: plan-1-foundation
status: done
depends_on: []
test_commit: null
feat_commit: 43dca3a
---

# P1-S1: Toolchain spike

- [x] `brew install rustup && rustup default stable && rustup target add x86_64-pc-windows-gnu`
- [x] `cargo install --locked tauri-cli@^2 cargo-deny cargo-nextest cargo-llvm-cov` and
  `cargo install --locked cargo-machete taplo-cli typos-cli`;
  `brew install actionlint`
- [x] In `spike/hello`, scaffold Tauri 2 + React-TS; `cargo tauri dev` opens a window on macOS.
- [x] `colima start`; build it in Docker (`rust:1` + `libwebkit2gtk-4.1-dev libgtk-3-dev
  librsvg2-dev libssl-dev`) → `cargo build` succeeds.
- [x] Docker with `mingw-w64`: `cargo check --target x86_64-pc-windows-gnu` → success.
- [x] Results to `docs/spikes/s1-toolchain.md` (committed after P1-T01 creates the repo).
