---
id: P5-T16
title: "C#"
plan: plan-5-editor
status: done
depends_on: [P5-T15]
test_commit: 20425eb4929ca946fe9836b04b87bfe6009e3504
feat_commit: 61128f668b6906224cf85bdce933e3f413bffb47
---

# P5-T16: C# language server

Lane L, third, in P5-T14's shape. The C# server is a `dotnet` global tool; the cheap rule decides
here whether it installs with one command on a system that has a `dotnet` SDK, and P5-S1's E7
recorded which SDK its pinned version needs.

## Files

- Modify: `crates/peroun-lsp/src/languages/mod.rs`, `xtask/src/lsp.rs`, `.github/workflows/ci.yml`
  (the `dotnet` SDK step of the `lsp` job, if the rule passes)
- Create: `crates/peroun-lsp/src/languages/csharp.rs`
- Tests: `crates/peroun-lsp/tests/lang_csharp.rs`, `fixtures/editor/lsp/csharp/`
- Changelog: none

## Behaviour

- **Row:** group `csharp`, name "C#", files `cs` (`csharp`), program `csharp-ls`, no arguments,
  markers `*.sln`, `*.slnx`, `*.csproj`, not topmost, hint `dotnet tool install --global csharp-ls
  --version 0.16.0` (the newest that runs on SDK 8, the controller's ruling; the spec's table gives
  each version's SDK), settings `{}`, init options `{}`.
- **Install:** `dotnet` with `csharp-ls` 0.16.0 (the pin of the hint). P5-S1's E7: 0.16.0 installs
  (9 s) and runs on SDK 8.0.424, while 0.17.0, 0.20.0 and 0.21.0 refuse to install there; the CI
  runner (`ubuntu-latest`) has SDKs 8, 9, 10 and 11, so 0.16.0 runs there too. It publishes no
  diagnostics: it offers them on request (`diagnosticProvider`), empty until its project has
  loaded (about 1.4 s for the probe's sample, no `dotnet restore` needed), which P5-T06's pulled
  diagnostics cover; go to definition answered; 228 MiB resident. If 0.16.0 does not run on one of them,
  installing another SDK as part of `cargo xtask lsp --install` is not one command of a tool the
  system has, so the rule fails and this task stops as P5-T14 says (C#, Rust and C++ then move to
  Plan 5b in priority order).
- A server that ends at start (a missing runtime) shows "<name> stopped" with its error output in
  "Show output" (P5-T09's item over the core's ring), so the owner sees which SDK it asked for.
- **Sample:** `Sample.csproj` (an SDK-style console project for the runner's SDK, nothing to
  restore from the network), `Lib.cs` with `public static class Lib { public static string
  Greet(string name) => "hello " + name; }`, and `Program.cs` calling `Lib.Greet(42);`: an error
  on that line, and the definition in `Lib.cs`.

## Tests

- `csharp_row`; `csharp_sample` (`#[ignore]`, `cargo xtask lsp csharp`); `lsp_installs_are_pinned`
  covers `csharp`.

## Steps

- [ ] Tests and sample in a sparse worktree; they fail. Commit `test(P5-T16): …`.
- [ ] The row and the install; the CI step.
- [ ] `cargo xtask lsp --install csharp`, `cargo xtask lsp csharp` on macOS and in the Linux
  container; the cheap rule's record, or the stop.
- [ ] `cargo xtask check` passes. `feat(P5-T16): …`.
