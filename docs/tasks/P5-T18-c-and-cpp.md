---
id: P5-T18
title: "C and C++"
plan: plan-5-editor
status: done
depends_on: [P5-T17]
test_commit: c8d714535a096a77677aaaac3a7c85bb8be6a249
feat_commit: 62937fcd127a29bb87d638a1d9472553bd87ffe7
---

# P5-T18: C and C++

Lane L, fifth and last of Plan 5's languages, in P5-T14's shape. The C and C++ server comes with
the system's compiler tools (on macOS with the command-line developer tools, on Linux as a
package), so `cargo xtask lsp` installs nothing for it and the CI job installs the system package.

## Files

- Modify: `crates/peroun-lsp/src/languages/mod.rs`, `xtask/src/lsp.rs`, `.github/workflows/ci.yml`
  (the package step of the `lsp` job)
- Create: `crates/peroun-lsp/src/languages/cpp.rs`
- Tests: `crates/peroun-lsp/tests/lang_cpp.rs`, `fixtures/editor/lsp/cpp/`
- Changelog: none

## Behaviour

- **Row:** group `cpp`, name "C and C++", files `c`, `h` (`c`), `cc`, `cpp`, `cxx`, `hh`, `hpp`,
  `hxx` (`cpp`), program `clangd`, args `--background-index=false` (no index of the whole project
  written to disk) and nothing that names a compiler to query (`--query-driver` would run one),
  markers `compile_commands.json`, `compile_flags.txt`, `.clangd`, `CMakeLists.txt`, hint `clangd`
  (the program to install with the system's package manager), settings `{}`, init options `{}`.
- **Install:** `system`; the CI job installs the distribution's `clangd` package first (P5-S1's
  E7: the `ubuntu-latest` runner has Clang 16 to 18 but no `clangd`; Ubuntu 24.04's package is
  18). On the probe's machines: Apple `clangd` 21.0.0 from the system's tools and Debian 12's
  14.0.6, both publishing the sample's error in under 0.1 s and answering go to definition (the
  declaration in the header).
- **Sample:** `compile_flags.txt` (`-std=c++17`), `lib.h` declaring `int twice(int x);` with its
  definition in `lib.cpp`, and `main.cpp` including it and calling `twice("x");`: an error on that
  line, and the definition of `twice` in `lib.h` (its declaration, which is what the server
  answers without an index).

## Tests

- `cpp_row`; `cpp_sample` (`#[ignore]`, `cargo xtask lsp cpp`); `lsp_installs_are_pinned`
  accepts `cpp` as a `system` group.

## Steps

- [ ] Tests and sample in a sparse worktree; they fail. Commit `test(P5-T18): …`.
- [ ] The row; the CI package step.
- [ ] `cargo xtask lsp cpp` on macOS (the system's tools) and in the Linux container; the cheap
  rule's record, or the stop.
- [ ] `cargo xtask check` passes. `feat(P5-T18): …`.
