---
id: P5-T17
title: "Rust"
plan: plan-5-editor
status: done
depends_on: [P5-T16]
test_commit: 892365eff2cda35fb0155ff5396a936847fee11c
feat_commit: 12fcb5d66da7da6dd3e9945064584178bd20c2ca
---

# P5-T17: Rust

Lane L, fourth, in P5-T14's shape. The Rust server comes as a component of the Rust toolchain.

## Files

- Modify: `crates/peroun-lsp/src/languages/mod.rs`, `xtask/src/lsp.rs`
- Create: `crates/peroun-lsp/src/languages/rust.rs`
- Tests: `crates/peroun-lsp/tests/lang_rust.rs`, `fixtures/editor/lsp/rust/`
- Changelog: none

## Behaviour

- **Row:** group `rust`, name "Rust", files `rs` (`rust`), program `rust-analyzer`, no arguments,
  marker `Cargo.toml`, topmost (a workspace's root), hint `rustup component add rust-analyzer
  rust-src`, settings `{ "rust-analyzer": { "checkOnSave": false } }` (answered to
  `workspace/configuration` for its `rust-analyzer` section), init options `{ "checkOnSave": false
  }` (the server reads its initialisation options without the section name); no build on each
  save, while the server's own analysis still runs build scripts and procedural macros as its
  defaults do, which the consent bar covers.
- **Install:** `rustup` with the components `rust-analyzer` and `rust-src` (without the standard
  library's source the server cannot resolve `std`) for the repository's pinned toolchain; the
  program from `rustup which rust-analyzer`. P5-S1's E7 (1.100.1): with `checkOnSave` off the
  server publishes nothing; its own diagnostics ("expected 2 arguments, found 1") come only on
  request (`diagnosticProvider`), which P5-T06's pulled diagnostics cover, and it asks for a
  refresh when ready; with the default check it published `cargo check`'s errors in 1.4 to 3.2 s.
  Definition answered; 583 MiB resident with its two macro servers.
- **Sample:** a Cargo package `fake-sample` with no dependencies (nothing fetched): `src/lib.rs`
  holding `pub fn greet(name: &str) -> String` and `src/main.rs` calling `fake_sample::greet(42);`:
  a type error on that line, and the definition in `src/lib.rs`. The sample keeps its own
  `target/` out of the repository (the test points `CARGO_TARGET_DIR` at a temporary folder).

## Tests

- `rust_row`; `rust_sample` (`#[ignore]`, `cargo xtask lsp rust`); `lsp_installs_are_pinned`
  covers `rust`.

## Steps

- [ ] Tests and sample in a sparse worktree; they fail. Commit `test(P5-T17): …`.
- [ ] The row and the install.
- [ ] `cargo xtask lsp --install rust`, `cargo xtask lsp rust` on macOS and in the Linux container;
  the cheap rule's record, or the stop.
- [ ] `cargo xtask check` passes. `feat(P5-T17): …`.
